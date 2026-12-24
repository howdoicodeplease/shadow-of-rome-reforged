//! Headless boot: runs the game from the disc image without a window and
//! reports how far it gets.
//!
//! `sor-boot --iso GAME.iso [--frames N] [--elf SLES_529.50]
//!           [--play GAME_FOLDER (an installed game\ folder instead of --iso)]
//!           [--status PORT_STATUS.md] [--lenient] [--trace] [--pc-boot]
//!           [--partial IMAGE RANGES] [--reads FILE]
//!           [--press FRAME:HEXBUTTONS ...] [--difficulty LEVEL | --difficulty-hooks]`
//!
//! `--difficulty LEVEL` installs the PC difficulty hooks with LEVEL (Story,
//! Easy, Normal, Hard, Extreme, Nightmare, Insane, Custom) highlighted, as
//! the PC menu would, so the run's difficulty select commits it;
//! `--difficulty-hooks` installs them with nothing highlighted.
//!
//! `--press` holds pad 1 buttons (libpad bits, e.g. 40 = Cross, 800 = Start)
//! for six frames from FRAME.
//! `--hold HEXBUTTONS` holds pad 1 buttons on every frame;
//! `--crowd-latch` tells the machine R1 is held by the PC lock-on toggle
//! (see `sor_machine::AUDIENCE_MOVE`); `--crowd-latch-mask HEX` names the
//! latched game pad bits (800 = R1 lock-on, 100 = L2 crouch).

#![forbid(unsafe_code)]

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use sor_machine::disc::{FileDisc, LoggedDisc, PartialDisc};
use sor_machine::{describe, Boot, BootOptions, RunState};
use sor_platform::cdvd::Disc;

#[path = "support/live_test.rs"]
mod live_test;
#[path = "support/live_side_test.rs"]
mod live_side_test;

fn main() {
    std::panic::set_hook(Box::new(|info| {
        if let Some(s) = info.payload().downcast_ref::<String>() {
            let first = s.lines().next().unwrap_or("");
            eprintln!("[panic] {first} at {:?}", info.location());
        } else if let Some(s) = info.payload().downcast_ref::<&str>() {
            eprintln!("[panic] {s} at {:?}", info.location());
        }
    }));
    let mut iso: Option<PathBuf> = None;
    let mut play: Option<PathBuf> = None;
    let mut partial: Option<(PathBuf, PathBuf)> = None;
    let mut elf: Option<PathBuf> = None;
    let mut frames: u64 = 600;
    let mut status: Option<PathBuf> = None;
    let mut reads_out: Option<PathBuf> = None;
    let mut dump_ram: Option<PathBuf> = None;
    let mut presses: Vec<(u64, u16)> = Vec::new();
    let mut hold: u16 = 0;
    let mut crowd_latch = 0u32;
    // `--orbit`: the PC orbit camera on (no mouse or stick turning).
    let mut orbit = false;
    // (from, frames, left x, left y) and (addr, len, from, to, every).
    let mut sticks: Vec<(u64, u64, u8, u8)> = Vec::new();
    let mut peeks: Vec<(u32, usize, u64, u64, u64)> = Vec::new();
    let mut opts = BootOptions::default();
    let mut skip_events = false;
    let mut difficulty: Option<Option<sor_machine::difficulty::Level>> = None;
    // Snapshot tests: take one at the first frame >= snap_at where it can
    // be taken; with snap_test K, run K frames, load it again, run the same
    // K frames and compare every frame's state and output.
    let mut snap_at: Option<u64> = None;
    let mut snap_test: Option<u64> = None;
    // --rewind-test K[:E]: fast rewind check. A rewind point every frame;
    // every E frames (default 1) go back K frames and play them again with
    // the same input: each replayed frame must hash as it did the first
    // time.
    let mut rewind_test: Option<(u64, u64)> = None;
    let mut snap_out: Option<PathBuf> = None;
    let mut snap_in: Option<PathBuf> = None;
    let mut enemies_pct: Option<u16> = None;
    let mut coop_players: Option<u8> = None;
    // --parry LEVEL (0 off, 1 generous, 2 normal, 3 strict), --parry-ext
    // FRAME (a VR-style press), --parry-log EVERY (player state lines).
    let mut parry_level: Option<u32> = None;
    let mut parry_ext: Vec<u64> = Vec::new();
    let mut parry_log: u64 = 0;
    // --vr-sword-test FROM:TO (scripted real-blade swings at the nearest
    // enemy), --vr-grab-test FROM (pick up the nearest loose prop, lift,
    // throw), --vr-units U (world scale), --vr-feed-only (hands fed, both
    // options off: must change nothing).
    let mut vr_sword_test: Option<(u64, u64)> = None;
    let mut vr_grab_test: Option<u64> = None;
    let mut vr_units: f32 = 100.0;
    let mut vr_feed_only = false;
    // Player 2's pad: (from, frames, buttons, lx, ly).
    let mut pad2: Vec<(u64, u64, u16, u8, u8)> = Vec::new();
    let mut coop_log: u64 = 0;
    let mut coop_join = false;
    let mut coop_life: Vec<(u64, u32, i16)> = Vec::new();
    let mut coop_tp: Vec<(u64, u32, u32)> = Vec::new();
    let mut set_level: Option<sor_machine::difficulty::Level> = None;
    let mut enemy_log: Option<u64> = None;
    let mut hash_log: Option<PathBuf> = None;
    // --rate R|uneven[:live][:noise]: pictures between the game's steps, as at R
    // pictures a second (sor_machine::rate_test); --rate-log FILE: what each
    // shows. --ram-at F:FILE: main RAM after frame F; --ram-diff F:FILE:
    // compare with such a file and name what differs (SOR_WRITERS=1).
    let mut rate: Option<sor_machine::rate_test::RateTest> = None;
    let mut rate_log: Option<PathBuf> = None;
    let mut mouse: Option<sor_machine::OrbitIn> = None;
    let mut first_person = false;
    // --pads FILE: recorded input (sor_machine::rate_test::Pads), in place
    // of --press, --hold and --stick.
    let mut pads_file: Option<sor_machine::rate_test::Pads> = None;
    let mut ram_at: Option<(u64, PathBuf)> = None;
    let mut ram_diff: Option<(u64, PathBuf)> = None;
    // Fight log (sor_machine::fight_log): what happens in a fight and when.
    let mut fight_log: Option<PathBuf> = None;
    // Delta time: install the hook; scale S from frame F on ("S@F", or "S").
    let mut delta: Option<(f32, u64)> = None;
    // Debug tools (sor_machine::debug): installed, a start, warps, god mode,
    // and how often to print where the game is.
    let mut live_rate: Option<String> = None;
    let mut side_rate: Option<String> = None;
    let mut dbg_hook = false;
    let mut octavian: Option<sor_machine::octavian::Mode> = None;
    // Travel map (sor_machine::travel): mode, the answer the menu gets
    // (place index or "stay") and a test exit to the map at FRAME[:SCENARIO].
    let mut travel: Option<sor_machine::travel::Mode> = None;
    let mut travel_answer = String::from("stay");
    let mut travel_test: Option<(u64, Option<u16>)> = None;
    // --travel-here FRAME:SCENARIO:N: open the map in the hub (travel::here)
    // and go to its place N.
    let mut travel_here: Option<(u64, u16, usize)> = None;
    // Haptics: install the read-only hook and print its events.
    let mut haptics = false;
    let mut shelf = false;
    let mut card_messages = false;
    let mut blood: Option<u32> = None;
    let mut instant_fades = false;
    let mut bring_back: Option<String> = None;
    let mut catalog = false;
    let mut dbg_start: Option<sor_machine::debug::Place> = None;
    let mut dbg_warps: Vec<(u64, sor_machine::debug::Place)> = Vec::new();
    let mut dbg_god = false;
    // F1 > Cheats: game bits (hex), PC cheats by name, log every N frames.
    let mut cheat_bits: Option<u32> = None;
    let mut cheat_names: Vec<String> = Vec::new();
    let mut cheat_log: u64 = 0;
    let mut dbg_one_hit = false;
    let mut dbg_info: Option<u64> = None;
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        match a.as_str() {
            "--iso" => iso = it.next().map(Into::into),
            "--play" => play = it.next().map(Into::into),
            "--partial" => {
                let img = it.next().map(PathBuf::from);
                let rng = it.next().map(PathBuf::from);
                partial = img.zip(rng);
            }
            "--elf" => elf = it.next().map(Into::into),
            "--frames" => frames = it.next().and_then(|v| v.parse().ok()).unwrap_or(frames),
            "--status" => status = it.next().map(Into::into),
            "--reads" => reads_out = it.next().map(Into::into),
            "--dump-ram" => dump_ram = it.next().map(Into::into),
            "--hold" => hold = u16::from_str_radix(&it.next().unwrap_or_default(), 16).unwrap_or_else(|_| die("--hold HEXBUTTONS")),
            "--orbit" => orbit = true,
            "--crowd-latch" => crowd_latch |= sor_machine::PAD_R1,
            "--crowd-latch-mask" => crowd_latch |= u32::from_str_radix(&it.next().unwrap_or_default(), 16).unwrap_or_else(|_| die("--crowd-latch-mask HEX")),
            "--press" => {
                let v = it.next().unwrap_or_default();
                let (f, b) = v.split_once(':').unwrap_or_else(|| die("--press FRAME:HEXBUTTONS"));
                let f = f.parse().unwrap_or_else(|_| die("--press frame"));
                let b = u16::from_str_radix(b, 16).unwrap_or_else(|_| die("--press buttons"));
                presses.push((f, b));
            }
            "--stick2" | "--press2" => {
                // Player 2's pad (port 2): --press2 F:HEX, --stick2 F:LEN:LX:LY.
                let v = it.next().unwrap_or_default();
                let p: Vec<&str> = v.split(':').collect();
                let n = |i: usize| p.get(i).copied().unwrap_or_else(|| die("--press2 F:HEX / --stick2 F:LEN:LX:LY"));
                if p.len() == 2 {
                    pad2.push((n(0).parse().unwrap_or(0), 6, u16::from_str_radix(n(1), 16).unwrap_or(0), 0x80, 0x80));
                } else {
                    pad2.push((n(0).parse().unwrap_or(0), n(1).parse().unwrap_or(0), 0, u8::from_str_radix(n(2), 16).unwrap_or(0x80), u8::from_str_radix(n(3), 16).unwrap_or(0x80)));
                }
            }
            "--stick" => {
                let v = it.next().unwrap_or_default();
                let p: Vec<&str> = v.split(':').collect();
                if p.len() != 4 {
                    die("--stick FRAME:LEN:LX:LY (hex LX/LY)");
                }
                sticks.push((
                    p[0].parse().unwrap_or_else(|_| die("--stick frame")),
                    p[1].parse().unwrap_or_else(|_| die("--stick len")),
                    u8::from_str_radix(p[2], 16).unwrap_or_else(|_| die("--stick lx")),
                    u8::from_str_radix(p[3], 16).unwrap_or_else(|_| die("--stick ly")),
                ));
            }
            "--peek" => {
                let v = it.next().unwrap_or_default();
                let p: Vec<&str> = v.split(':').collect();
                if p.len() != 5 {
                    die("--peek HEXADDR:LEN:FROM:TO:EVERY");
                }
                peeks.push((
                    u32::from_str_radix(p[0].trim_start_matches("0x"), 16).unwrap_or_else(|_| die("--peek addr")),
                    p[1].parse().unwrap_or_else(|_| die("--peek len")),
                    p[2].parse().unwrap_or_else(|_| die("--peek from")),
                    p[3].parse().unwrap_or_else(|_| die("--peek to")),
                    p[4].parse::<u64>().unwrap_or_else(|_| die("--peek every")).max(1),
                ));
            }
            "--skip-events" => skip_events = true,
            "--snap-at" => snap_at = it.next().and_then(|v| v.parse().ok()),
            "--snap-test" => snap_test = it.next().and_then(|v| v.parse().ok()),
            "--rewind-test" => {
                rewind_test = it.next().and_then(|v| {
                    let mut p = v.split(':');
                    let k = p.next()?.parse().ok()?;
                    let e = p.next().map_or(Some(1), |e| e.parse().ok())?;
                    Some((k, e))
                })
            }
            "--snap-out" => snap_out = it.next().map(Into::into),
            "--snap-in" => snap_in = it.next().map(Into::into),
            "--rate" => {
                use sor_machine::rate_test::{Method, Rate, RateTest};
                let v = it.next().map(|v| v.to_string()).unwrap_or_default();
                let mut parts = v.split(':');
                let r = parts.next().and_then(Rate::parse).unwrap_or_else(|| die("--rate R|uneven[:live][:noise]"));
                let (mut method, mut noise) = (Method::Whole, false);
                for p in parts {
                    match p {
                        "live" => method = Method::Live,
                        "noise" => noise = true,
                        _ => die("--rate R|uneven[:live][:noise]"),
                    }
                }
                let mut t = RateTest::new(r, method);
                t.noise = noise;
                rate = Some(t);
            }
            "--pads" => {
                let p = it.next().unwrap_or_else(|| die("--pads FILE"));
                let text = std::fs::read_to_string(&p).unwrap_or_else(|e| die(&format!("{p}: {e}")));
                pads_file = Some(sor_machine::rate_test::Pads::parse(&text).unwrap_or_else(|e| die(&format!("{p}: {e}"))));
            }
            // --mouse YAW:PITCH:STICK_YAW:STICK_PITCH: the orbit camera with
            // a steady turn (radians a step); --first-person: at the eyes.
            "--first-person" => first_person = true,
            "--mouse" => {
                let v: Vec<f32> = it.next().map(|v| v.split(':').filter_map(|x| x.parse().ok()).collect()).unwrap_or_default();
                let &[yaw, pitch, stick_yaw, stick_pitch] = &v[..] else { die("--mouse YAW:PITCH:STICK_YAW:STICK_PITCH") };
                mouse = Some(sor_machine::OrbitIn { yaw, pitch, stick_yaw, stick_pitch });
                orbit = true;
            }
            "--rate-log" => rate_log = it.next().map(Into::into),
            a @ ("--ram-at" | "--ram-diff") => {
                let v = it.next().and_then(|v| v.split_once(':').and_then(|(f, p)| Some((f.parse().ok()?, PathBuf::from(p)))));
                let v = Some(v.unwrap_or_else(|| die("--ram-at / --ram-diff F:FILE")));
                if a == "--ram-at" { ram_at = v } else { ram_diff = v }
            }
            "--fight-log" => fight_log = it.next().map(Into::into),
            "--hash-log" => hash_log = it.next().map(Into::into),
            "--lenient" => opts.lenient = true,
            "--pc-boot" => opts.pc_boot = Some(Default::default()),
            "--skip-logos" => opts.pc_boot.get_or_insert_with(Default::default).skip_logos = true,
            "--skip-intro" => opts.pc_boot.get_or_insert_with(Default::default).skip_intro = true,
            "--save-dir" => opts.save_dir = it.next().map(Into::into),
            "--trace" => opts.trace_first_calls = true,
            "--difficulty" => {
                let v = it.next().unwrap_or_default();
                difficulty = Some(Some(sor_machine::difficulty::Level::parse(&v).unwrap_or_else(|| die("--difficulty LEVEL"))));
            }
            "--difficulty-hooks" => difficulty = Some(None),
            "--coop" => coop_players = Some(it.next().and_then(|v| v.parse().ok()).unwrap_or_else(|| die("--coop PLAYERS"))),
            "--coop-join" => coop_join = true,
            "--parry" => parry_level = Some(it.next().and_then(|v| v.parse().ok()).unwrap_or_else(|| die("--parry 0-3"))),
            "--parry-ext" => parry_ext.push(it.next().and_then(|v| v.parse().ok()).unwrap_or_else(|| die("--parry-ext FRAME"))),
            "--vr-sword-test" => {
                let v = it.next().unwrap_or_default();
                let (a, b) = v.split_once(':').unwrap_or_else(|| die("--vr-sword-test FROM:TO"));
                vr_sword_test = Some((a.parse().unwrap_or_else(|_| die("from")), b.parse().unwrap_or_else(|_| die("to"))));
            }
            "--vr-grab-test" => vr_grab_test = Some(it.next().and_then(|v| v.parse().ok()).unwrap_or_else(|| die("--vr-grab-test FROM"))),
            "--vr-units" => vr_units = it.next().and_then(|v| v.parse().ok()).unwrap_or_else(|| die("--vr-units U")),
            "--vr-feed-only" => vr_feed_only = true,
            "--parry-log" => parry_log = it.next().and_then(|v| v.parse().ok()).unwrap_or_else(|| die("--parry-log EVERY")),
            "--coop-tp" => {
                let v = it.next().unwrap_or_default();
                let p: Vec<u64> = v.split(':').map(|x| x.parse().unwrap_or_else(|_| die("--coop-tp FRAME:PLAYER:BESIDE"))).collect();
                if p.len() != 3 { die("--coop-tp FRAME:PLAYER:BESIDE"); }
                coop_tp.push((p[0], p[1] as u32, p[2] as u32));
            }
            "--coop-life" => {
                let v = it.next().unwrap_or_default();
                let p: Vec<&str> = v.split(':').collect();
                if p.len() != 3 { die("--coop-life FRAME:PLAYER(1-4):LIFE"); }
                coop_life.push((p[0].parse().unwrap_or_else(|_| die("frame")), p[1].parse().unwrap_or_else(|_| die("player")), p[2].parse().unwrap_or_else(|_| die("life"))));
            }
            "--coop-log" => coop_log = it.next().and_then(|v| v.parse().ok()).unwrap_or_else(|| die("--coop-log N")),
            "--enemies" => enemies_pct = Some(it.next().and_then(|v| v.trim_end_matches('%').parse().ok()).unwrap_or_else(|| die("--enemies PERCENT"))),
            "--set-level" => {
                let v = it.next().unwrap_or_default();
                set_level = Some(sor_machine::difficulty::Level::parse(&v).unwrap_or_else(|| die("--set-level LEVEL")));
            }
            "--enemy-log" => enemy_log = it.next().and_then(|v| v.parse().ok()),
            "--delta" => {
                let v = it.next().unwrap_or_default();
                let (sc, from) = v.split_once('@').unwrap_or((v.as_str(), "0"));
                delta = Some((sc.parse().unwrap_or(1.0), from.parse().unwrap_or(0)));
            }
            "--live" => live_rate = Some(it.next().unwrap_or_else(|| die("--live HZ|uneven[:full|:near]"))),
            "--live-side" => side_rate = Some(it.next().unwrap_or_else(|| die("--live-side HZ|uneven[:check|:check2|:pace|:pace-own]"))),
            "--debug-hook" => dbg_hook = true,
            "--octavian" => octavian = Some(sor_machine::octavian::Mode::parse(&it.next().unwrap_or_default()).unwrap_or_else(|| die("--octavian play|skip|cutscenes"))),
            "--travel" => travel = Some(sor_machine::travel::Mode::parse(&it.next().unwrap_or_default()).unwrap_or_else(|| die("--travel menu|original"))),
            "--travel-here" => {
                let v = it.next().unwrap_or_default();
                let p: Vec<&str> = v.split(':').collect();
                const BAD: &str = "--travel-here FRAME:SCENARIO(hex):N";
                if p.len() != 3 {
                    die(BAD);
                }
                travel_here = Some((
                    p[0].parse().unwrap_or_else(|_| die(BAD)),
                    u16::from_str_radix(p[1].trim_start_matches("0x"), 16).unwrap_or_else(|_| die(BAD)),
                    p[2].parse().unwrap_or_else(|_| die(BAD)),
                ));
            }
            "--travel-answer" => travel_answer = it.next().unwrap_or_default(),
            "--travel-test" => {
                let v = it.next().unwrap_or_default();
                let (fr, sc) = v.split_once(':').map_or((v.as_str(), None), |(a, b)| (a, Some(b)));
                let sc = sc.map(|x| u16::from_str_radix(x.trim_start_matches("0x"), 16).unwrap_or_else(|_| die("--travel-test FRAME[:SCENARIO hex]")));
                travel_test = Some((fr.parse().unwrap_or_else(|_| die("--travel-test frame")), sc));
            }
            "--haptics" => haptics = true,
            // More than ten saves: the save folder's shelf is on.
            "--shelf" => shelf = true,
            // The game's "do not switch off" boxes while loading/saving.
            "--card-messages" => card_messages = true,
            // Blood pools kept on the ground (64 = the game's own limit).
            "--blood" => blood = it.next().and_then(|v| v.parse().ok()),
            "--instant-fades" => instant_fades = true,
            // Moves a shelved save back into the card first (as Load Game
            // does), printing the file it went to.
            "--bring-back" => bring_back = it.next(),
            "--catalog" => catalog = true,
            "--debug-god" => dbg_god = true,
            "--cheats" => cheat_bits = Some(u32::from_str_radix(it.next().unwrap_or_default().trim_start_matches("0x"), 16).unwrap_or_else(|_| die("--cheats HEXBITS"))),
            "--cheat" => cheat_names.push(it.next().unwrap_or_else(|| die("--cheat vampire|crowd"))),
            "--cheat-log" => cheat_log = it.next().and_then(|v| v.parse().ok()).unwrap_or_else(|| die("--cheat-log N")),
            "--debug-one-hit" => dbg_one_hit = true,
            "--debug-start" => dbg_start = Some(parse_place(&it.next().unwrap_or_default())),
            "--debug-warp" => {
                let v = it.next().unwrap_or_default();
                let (fr, rest) = v.split_once(':').unwrap_or_else(|| die("--debug-warp FRAME:AREA[:DOOR[:SCENE]]"));
                dbg_warps.push((fr.parse().unwrap_or_else(|_| die("--debug-warp frame")), parse_place(rest)));
            }
            "--debug-info" => dbg_info = it.next().and_then(|v| v.parse().ok()),
            other => {
                eprintln!("unknown argument {other}");
                std::process::exit(2);
            }
        }
    }
    let inner: Box<dyn Disc + Send> = match (&iso, &partial) {
        (Some(p), _) => Box::new(FileDisc::open(p).unwrap_or_else(|e| die(&format!("{}: {e}", p.display())))),
        (None, Some((img, rng))) => Box::new(PartialDisc::open(img, rng).unwrap_or_else(|e| die(&format!("partial disc: {e}")))),
        _ if play.is_some() => Box::new(sor_install::ExtractedDisc::open(play.as_deref().unwrap()).unwrap_or_else(|e| die(&e))),
        _ => die("give --iso GAME.iso"),
    };
    // SOR_MUSIC_VOLUME=0..1: the player's Music volume (headless checks).
    if let Some(v) = std::env::var("SOR_MUSIC_VOLUME").ok().and_then(|v| v.parse::<f32>().ok()) {
        sor_audio::mix::set_gain(sor_audio::mix::Bus::Music, v);
    }
    // SOR_RTMUSIC_INLINE=1: the real-time music player reads its own copy
    // of the disc and plays into the tick's sound (headless check).
    if std::env::var_os("SOR_RTMUSIC_INLINE").is_some() {
        let open = || -> Option<Box<dyn Disc + Send>> { match (&iso, &partial) {
            (Some(p), _) => FileDisc::open(p).ok().map(|d| Box::new(d) as Box<dyn Disc + Send>),
            (None, Some((img, rng))) => PartialDisc::open(img, rng).ok().map(|d| Box::new(d) as Box<dyn Disc + Send>),
            _ => None,
        } };
        if let (Some(play), Some(search)) = (open(), open()) {
            sor_audio::rtmusic::set_source(play, search);
        }
    }
    struct Dyn(Box<dyn Disc + Send>);
    impl Disc for Dyn {
        fn sectors(&self) -> u32 {
            self.0.sectors()
        }
        fn read_sector(&mut self, lsn: u32, out: &mut [u8; 2048]) -> bool {
            self.0.read_sector(lsn, out)
        }
    }
    let reads = Arc::new(Mutex::new(Vec::new()));
    let disc = LoggedDisc { inner: Dyn(inner), reads: Arc::clone(&reads) };
    opts.port_status = status.and_then(|p| std::fs::read_to_string(p).ok());
    let elf = elf.map(|p| std::fs::read(&p).unwrap_or_else(|e| die(&format!("{}: {e}", p.display()))));
    let shelf_root = shelf.then(|| opts.save_dir.clone()).flatten();
    let mut boot = Boot::new(Box::new(disc), elf, opts).unwrap_or_else(|e| die(&e));
    if let (true, Some(m)) = (instant_fades, boot.machine()) {
        sor_machine::fades::install(m, sor_machine::fades::Handle::new(true));
    }
    if let (Some(n), Some(m)) = (blood, boot.machine()) {
        sor_machine::blood_limit::install(m, sor_machine::blood_limit::Handle::new(n));
    }
    if let (true, Some(m)) = (card_messages, boot.machine()) {
        m.pc_save.show_card_messages = true;
    }
    if let (Some(r), Some(m)) = (shelf_root, boot.machine()) {
        if let Some(id) = &bring_back {
            match sor_machine::shelf::bring_back_into(m, &r, id) {
                Ok(f) => eprintln!("BRING-BACK {id} -> file {}", f + 1),
                Err(e) => die(&format!("--bring-back: {e}")),
            }
        }
        m.pc_save.shelf_root = Some(r);
    }
    let diff = difficulty.map(|hl| {
        let h: sor_machine::difficulty::Handle = Default::default();
        h.lock().expect("difficulty").highlight = hl;
        if let Some(m) = boot.machine() {
            sor_machine::difficulty::install(m, h.clone());
        }
        h
    });
    // --enemies PCT: the enemy numbers hook on its own, scale forced
    // through its override (as a game mode would set it).
    let enemy_stats = enemies_pct.map(|p| {
        let m = boot.machine().expect("machine");
        let none = |_: &mut dyn sor_sim::guest::Guest| None;
        let (over, stats) = sor_machine::enemies::install(m, Box::new(none));
        *over.lock().expect("enemies") = Some(sor_machine::enemies::Scale::percent(p));
        stats
    });
    // SOR_GUARD_SIGHT=original|reduced|short: the guard sight hook.
    let guard_sight = std::env::var("SOR_GUARD_SIGHT").ok().and_then(|v| sor_machine::guard_sight::Level::parse(&v)).map(|l| {
        let m = boot.machine().expect("machine");
        sor_machine::guard_sight::global().set(l);
        sor_machine::guard_sight::install(m, sor_machine::guard_sight::global().clone());
        l
    });
    let fight = fight_log.as_ref().map(|_| sor_machine::fight_log::install(boot.machine().expect("machine")));
    // --parry LEVEL: the parry hook (sor_machine::parry).
    let parry = parry_level.map(|lv| {
        let m = boot.machine().expect("machine");
        let h = sor_machine::parry::Handle::default();
        h.set(sor_machine::parry::Timing::from_u32(lv));
        h.set_log(true);
        sor_machine::parry::install(m, h.clone());
        h
    });
    // VR physical sword / props (sor_machine::vr_physical), fed scripted hands.
    let vr_phys = (vr_sword_test.is_some() || vr_grab_test.is_some()).then(|| {
        let m = boot.machine().expect("machine");
        let h = sor_machine::vr_physical::Handle::default();
        h.set_sword(vr_sword_test.is_some() && !vr_feed_only);
        h.set_props(vr_grab_test.is_some() && !vr_feed_only);
        h.set_log(true);
        sor_machine::vr_physical::install(m, h.clone());
        h
    });
    let mut vrt = VrTest::default();
    // SOR_CHEATS_TITLE=1: the title's Cheats line too (with or without Co-op).
    let cheats_title = std::env::var_os("SOR_CHEATS_TITLE").is_some();
    let coop_title = (std::env::var_os("SOR_COOP_TITLE_PROBE").is_some() || std::env::var_os("SOR_COOP_TITLE").is_some() || cheats_title).then(|| boot.machine().map(sor_machine::coop_title::install)).flatten();
    if let Some(h) = &coop_title {
        h.lock().expect("title").cheats = cheats_title;
        h.lock().expect("title").enabled = std::env::var_os("SOR_COOP_TITLE").is_some();
    }
    // SOR_COOP_MODE=waves: Survive Together.
    let coop_mode = std::env::var("SOR_COOP_MODE").ok().and_then(|v| {
        let h = sor_machine::coop_modes::install(boot.machine()?);
        h.lock().expect("mode").mode = match v.as_str() { "teams" => sor_machine::coop_modes::Mode::Teams, "versus" => sor_machine::coop_modes::Mode::Versus, "off" => sor_machine::coop_modes::Mode::Off, _ => sor_machine::coop_modes::Mode::Waves };
        // SOR_PVP_REACH=1: player 1's swings always reach player 2.
        h.lock().expect("mode").test_reach = std::env::var_os("SOR_PVP_REACH").is_some();
        Some(h)
    });
    // SOR_ARENA_FILE=F: plays an Arena Maker file (warp to its place with
    // --debug-warp). SOR_ARENA_EDIT=W: wave W stands still, as in the
    // editor. SOR_ARENA_SLAY=N: one foe falls every N ticks.
    let maker = boot.machine().and_then(sor_machine::arena_maker::from_env);
    // SOR_WEEK=N: the Weekly Challenge of week N (`weekly::Week`), from the
    // area being played. SOR_WEEK_DIE=F: the player falls F ticks into the
    // first try. SOR_ARENA_SLAY as above.
    let (maker, week) = match boot.machine().and_then(sor_machine::weekly::from_env) {
        Some((h, w)) => (Some(h), Some(w)),
        None => (maker, None),
    };
    let mut week_over = 0u32;
    // SOR_TEAMS=PLACE:SIZE:TEAMS: Team Fights (with SOR_COOP_MODE=teams;
    // sor_machine::team_fights::from_env).
    let teams = boot.machine().and_then(sor_machine::team_fights::from_env);
    // SOR_BOSS_RUSH=N: Boss Rush from boss N (0 = first) once the game is
    // in an area; "off" = the hook installed but off. SOR_RUSH_SLAY=F: the
    // bosses fall F frames into each fight. SOR_RUSH_DIE=F: the player
    // falls F frames into the first try at each boss.
    let rush_env = |k: &str| std::env::var(k).ok().and_then(|v| v.parse::<u32>().ok());
    let rush = std::env::var("SOR_BOSS_RUSH").ok().and_then(|v| {
        let h = sor_machine::boss_rush::install(boot.machine()?);
        if let Ok(n) = v.parse() {
            let mut s = sor_machine::boss_rush::lock(&h);
            s.start(n, true);
            s.test_slay = rush_env("SOR_RUSH_SLAY");
            s.test_die = rush_env("SOR_RUSH_DIE");
        }
        Some(h)
    });
    // SOR_ARENA_TIPS=0: the first arena's tutorial boxes stay closed (as
    // in the PC's arena modes); =1: the hook installed but off. The count
    // is printed at the end.
    let arena_tips = std::env::var("SOR_ARENA_TIPS").ok().and_then(|v| {
        let (h, n) = sor_machine::arena_tips::install(boot.machine()?);
        h.set(v == "0");
        Some((h, n))
    });
    // SOR_COOP_STATS=1 (2 = also log every hit): kills per player.
    let coop_stats = std::env::var("SOR_COOP_STATS").ok().and_then(|v| {
        let h = sor_machine::coop_stats::install(boot.machine()?);
        let mut s = h.lock().expect("stats");
        s.enabled = true;
        s.probe = v == "2";
        drop(s);
        Some(h)
    });
    // --coop N: N players (the extra ones made by the co-op hook).
    let coop = coop_players.map(|n| {
        let m = boot.machine().expect("machine");
        let h = sor_machine::coop::install(m);
        let mut st = h.lock().expect("coop");
        st.want = n;
        st.join_now = coop_join;
        // SOR_COOP_SPLIT=1: as local split screen (the camera on player 1).
        st.split = std::env::var_os("SOR_COOP_SPLIT").is_some();
        drop(st);
        h
    });
    // SOR_TRIAL=SEED: Gladiator's Trial on Survive Together's waves (needs
    // SOR_COOP_MODE=waves). SOR_TRIAL_AUTO=F: everyone takes their first
    // card F frames after the picks open. SOR_TRIAL_SLAY=N: one enemy
    // falls every N frames (the game's scripted kill). SOR_TRIAL_GIVE=
    // "1:Heavy Hand,2:Bond": abilities at the start (player:name).
    let trial = std::env::var("SOR_TRIAL").ok().and_then(|v| {
        let modes = coop_mode.clone()?;
        let h = sor_machine::trial::install(boot.machine()?, modes);
        let mut s = h.lock().expect("trial");
        s.start(v.parse().unwrap_or(1));
        s.test_auto = std::env::var("SOR_TRIAL_AUTO").ok().and_then(|v| v.parse().ok());
        s.test_slay = std::env::var("SOR_TRIAL_SLAY").ok().and_then(|v| v.parse().ok());
        for g in std::env::var("SOR_TRIAL_GIVE").unwrap_or_default().split(',').filter(|g| !g.is_empty()) {
            let (p, n) = g.split_once(':').unwrap_or(("1", g));
            let p = p.trim().parse::<usize>().unwrap_or(1).clamp(1, 4) - 1;
            let a = sor_machine::trial::Ability::parse(n).unwrap_or_else(|| die("SOR_TRIAL_GIVE: unknown ability"));
            s.test_give.push((p, a));
        }
        drop(s);
        Some(h)
    });
    // SOR_MIX=SEED: the arena mix on the waves (sor_machine::arena_mix::from_env).
    let mix = coop_mode.clone().and_then(|modes| sor_machine::arena_mix::from_env(boot.machine()?, modes));
    let delta_scale = delta.map(|_| {
        let s = sor_machine::delta::Scale::default();
        if let Some(m) = boot.machine() {
            sor_machine::delta::install(m, s.clone());
        }
        s
    });
    let dbg = (dbg_hook || dbg_start.is_some() || dbg_god || dbg_one_hit || !dbg_warps.is_empty()).then(|| {
        let m = boot.machine().expect("machine");
        let h = sor_machine::debug::install(m);
        let mut c = h.lock().expect("debug");
        c.start = dbg_start;
        c.god = dbg_god;
        c.one_hit = dbg_one_hit;
        drop(c);
        h
    });
    // The cheats hook (installed with --cheats/--cheat/--cheat-log; all
    // off unless asked).
    let cheats = (cheat_bits.is_some() || !cheat_names.is_empty() || cheat_log > 0).then(|| {
        let m = boot.machine().expect("machine");
        let h = sor_machine::cheats::install(m);
        let mut c = sor_machine::cheats::lock(&h);
        c.game = cheat_bits.unwrap_or(0) & sor_machine::cheats::GAME_BITS;
        for n in &cheat_names {
            match n.as_str() {
                "vampire" => c.vampire = true,
                "crowd" => c.crowd = true,
                _ => die("--cheat vampire|crowd"),
            }
        }
        drop(c);
        h
    });
    let oct = octavian.and_then(|mo| {
        sor_machine::octavian::set_mode(mo);
        sor_machine::octavian::set_recap(std::env::var("SOR_OCT_RECAP").map_or(true, |v| v != "0"));
        sor_machine::octavian::set_coins(std::env::var("SOR_OCT_COINS").map_or(true, |v| v != "0"));
        boot.machine().map(sor_machine::octavian::install)
    });
    let travel_h = travel.and_then(|mo| {
        sor_machine::travel::set_mode(mo);
        boot.machine().map(sor_machine::travel::install)
    });
    // Census/test aid: an event that calls a sub-script its area did not
    // load (warped in) is passed over instead of jumping to 0.
    if std::env::var_os("SOR_SCRIPT_GUARD").is_some() {
        struct Guard;
        impl sor_machine::hooks::CallHook for Guard {
            fn name(&self) -> &str {
                "script guard"
            }
            fn addrs(&self) -> Vec<u32> {
                vec![0x002a_ab30]
            }
            fn before(&mut self, cx: &mut sor_machine::hooks::HookCx<'_>, call: &mut sor_machine::hooks::Call) {
                let ev = call.int.first().copied().unwrap_or(0) as u32;
                let g = cx.guest();
                let p = g.read_u32(ev.wrapping_add(0x2b0));
                let id = u32::from(g.read_u8(p.wrapping_add(1)));
                if g.read_u32(0x004b_fa04) <= id {
                    g.write_u32(ev.wrapping_add(0x2b0), p.wrapping_add(2));
                    call.ret = Some((1, sor_ps2::Ps2F32::ZERO));
                }
            }
        }
        if let Some(m) = boot.machine() {
            m.hooks.get_or_insert_with(|| Box::new(sor_machine::hooks::Hooks::new())).add(Box::new(Guard));
        }
    }
    let story = std::env::var_os("SOR_STORY_TRACE").and_then(|_| boot.machine().map(sor_machine::story_trace::install));
    let mut story_state: Vec<u8> = Vec::new();
    let hap_q = if haptics { boot.machine().map(sor_machine::haptics::install) } else { None };
    let t0 = std::time::Instant::now();
    let mut packets = 0usize;
    let mut packet_bytes = 0usize;
    let mut f: u64 = 0;
    if let Some(p) = &snap_in {
        let data = std::fs::read(p).unwrap_or_else(|e| die(&format!("{}: {e}", p.display())));
        boot.restore(&data).unwrap_or_else(|e| die(&format!("snapshot: {e}")));
        f = boot.frames;
        println!("SNAPSHOT loaded {} ({} bytes), next frame {f}", p.display(), data.len());
    }
    // --set-level LEVEL: puts a PC level's block in RAM now (on the
    // game's current level as its base), as if the game had been started
    // on it. Needs --difficulty-hooks for the hooks to act on it.
    if let (Some(l), Some(m)) = (set_level, boot.machine()) {
        use sor_machine::difficulty as d;
        let base = m.ram.rd(d::GAME_LEVEL);
        let active = l.tuning(&d::Tuning::default()).map(|t| d::Active { level: l, tuning: d::Tuning { base, ..t } });
        d::write_active(m, active);
        println!("LEVEL set {} (base {}): {:?}", l.name(), d::level_name(base), d::read_active(m));
    }
    let mut taken: Option<(u64, Vec<u8>)> = None;
    let mut prev_ram: Vec<u8> = Vec::new();
    let mut first_hashes: Vec<u64> = Vec::new();
    let mut second_hashes: Vec<u64> = Vec::new();
    let mut replaying = false;
    #[allow(clippy::type_complexity)]
    let mut first_rams: Vec<(Vec<u8>, (usize, usize, usize), Vec<Vec<u8>>, Vec<(u32, u64)>)> = Vec::new();
    let mut hashes_out = String::new();
    let mut last_reason = String::new();
    let mut rw = sor_machine::rewind::Rewind::new(rewind_test.map_or(1, |(k, _)| k as usize + 2));
    let mut rw_hash: std::collections::HashMap<u64, u64> = Default::default();
    let mut rw_key: std::collections::HashMap<u64, u64> = Default::default();
    let (mut rw_ok, mut rw_bad, mut rw_loads, mut rw_next) = (0u64, 0u64, 0u64, 0u64);
    let (mut rw_save_us, mut rw_load_us, mut rw_saves, mut rw_pages, mut rw_load_pages) = (0u64, 0u64, 0u64, 0usize, 0usize);
    let mut rw_last = String::new();
    let mut live_side = side_rate.map(|r| live_side_test::Side::new(&r));
    let mut live = live_rate.map(|r| live_test::Live::new(&r));
    let pad_at = |f: u64| {
        let buttons = presses.iter().filter(|p| p.0 <= f && f < p.0 + 6).fold(hold, |a, p| a | p.1);
        let mut input = sor_platform::pad::PadInput { buttons, ..Default::default() };
        for &(from, len, lx, ly) in &sticks {
            if from <= f && f < from + len {
                input.sticks[2] = lx;
                input.sticks[3] = ly;
            }
        }
        input
    };
    let rate_from = f;
    if let Some(r) = &mut rate {
        r.mouse = mouse;
    }
    while f < frames {
        let mut live_pad = sor_platform::pad::PadInput::default();
        if let Some(m) = boot.machine() {
            m.crowd_latched = crowd_latch;
            if orbit {
                m.orbit = Some(mouse.unwrap_or_default());
                m.lock_watch = true;
                m.first_person = first_person;
            }
            let input = pads_file.as_ref().map_or_else(|| pad_at(f), |p| p.step(f - rate_from));
            // As reforged does while Start is held: skip in-engine scenes and movies.
            m.skip_event = skip_events && input.buttons & 0x800 != 0;
            m.plat.pads.set_input(0, input);
            live_pad = input;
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
        }
        if let Some(m) = boot.machine() {
            if let Some((_, sc)) = travel_test.filter(|t| t.0 == f) {
                // What an event with flag 0x200 does on its way out
                // (classEVENT::event_exit): exit mode 5/0, to the map.
                let w8 = |m: &mut sor_machine::Machine, a: u32, v: u8| m.ram.wr(a, v);
                if let Some(sc) = sc {
                    w8(m, 0x552b30, sc as u8);
                    w8(m, 0x552b31, (sc >> 8) as u8);
                }
                w8(m, 0x4be2f8, 5);
                w8(m, 0x4be2f9, 0);
                w8(m, 0x4be2ea, 0xff);
                w8(m, 0x4be2eb, 0xff);
                let b = m.ram.rd(0x4ea16d);
                w8(m, 0x4ea16d, b | 0x08);
                println!("TRAVEL f{f}: exit to the map requested (scenario {:?})", sc);
                // SOR_TRAVEL_EARLY=N: the PC answers at once (travel::exit_to_map).
                if let (Some(n), Some(h)) = (std::env::var("SOR_TRAVEL_EARLY").ok().and_then(|v| v.parse::<usize>().ok()), &travel_h) {
                    match sor_machine::travel::exit_to_map(m, h) {
                        Some(r) => {
                            for (i, p) in r.places.iter().enumerate() {
                                println!("TRAVEL EARLY f{f} {i}: {:03x} \"{}\"{}", p.area, p.name, if p.here { " (here)" } else { "" });
                            }
                            if let Some(p) = r.places.get(n) {
                                sor_machine::travel::pick(h, p.area);
                            }
                        }
                        None => println!("TRAVEL EARLY f{f}: no map asked for"),
                    }
                }
            }
            if let Some((_, sc, n)) = travel_here.filter(|t| t.0 == f) {
                m.ram.wr(0x552b30, sc as u8);
                m.ram.wr(0x552b31, (sc >> 8) as u8);
                match sor_machine::travel::here(m) {
                    None => println!("TRAVEL HERE f{f}: not here"),
                    Some(r) => {
                        for (i, p) in r.places.iter().enumerate() {
                            println!("TRAVEL HERE f{f} {i}: {:03x} \"{}\"{}", p.area, p.name, if p.here { " (here)" } else { "" });
                        }
                        if let (Some(h), Some(p)) = (&travel_h, r.places.get(n)) {
                            sor_machine::travel::go(m, h, p.area);
                        }
                    }
                }
            }
            if travel_test.is_some_and(|t| f >= t.0 && f < t.0 + 12) || travel_here.is_some_and(|t| f >= t.0 && f < t.0 + 12) || std::env::var("SOR_TRAVEL_PEEK").ok().and_then(|v| v.parse::<u64>().ok()).is_some_and(|n| n > 0 && f % n == 0) {
                let r32 = |m: &mut sor_machine::Machine, a: u32| u32::from_le_bytes([0, 1, 2, 3].map(|i| m.ram.rd(a + i)));
                let fl = r32(m, 0x4ea16c);
                let ex = r32(m, 0x4be2f8);
                let rno = r32(m, 0x4c45b0);
                let jm = r32(m, 0x555980);
                let area = r32(m, 0x4be2e8) & 0xffff;
                println!("TRAVEL PEEK f{f}: area {area:03x} flags {fl:08x} exit {ex:08x} game rno {rno:08x} map rno {jm:08x}");
            }
            // SOR_MINIMAP_LOG=N: the mini map's view every N frames.
            if std::env::var("SOR_MINIMAP_LOG").ok().and_then(|v| v.parse::<u64>().ok()).is_some_and(|n| n > 0 && f % n == 0) {
                match sor_machine::minimap::read(m) {
                    Some(v) => print!("MINIMAP f{f}: {}", sor_machine::minimap::describe(&v)),
                    None => println!("MINIMAP f{f}: not playing"),
                }
            }
            for &(_, p) in dbg_warps.iter().filter(|w| w.0 == f) {
                let ok = sor_machine::debug::warp(m, p);
                println!("DEBUG f{f}: warp to area {:03x} door {} {}", p.area, p.door, if ok { "requested" } else { "refused" });
            }
            if dbg_info.is_some_and(|n| n > 0 && f % n == 0) {
                let i = sor_machine::debug::info(m);
                println!(
                    "DEBUG f{f}: area {:03x} door {} scene {} next {:03x} kind {} type {} mission {} chapter {} {:?}",
                    i.area, i.door, i.scene, i.next_area, i.area_kind, i.area_type, i.mission, i.chapter, i.chapter_name
                );
            }
        }
        if let (Some(ds), Some((sc, from))) = (&delta_scale, delta) {
            ds.set(if f >= from { sc } else { 1.0 });
        }
        if let Some(l) = live.as_mut() {
            l.before(&mut boot, live_pad);
        }
        if let Some(l) = live_side.as_mut().filter(|l| !l.paced()) {
            l.before(&mut boot, live_pad);
        }
        let __t0 = std::time::Instant::now();
        if let Some(h) = &fight {
            sor_machine::fight_log::lock(h).time = f as f64;
        }
        let out = match live_side.as_mut() {
            Some(l) if l.paced() => l.step_paced(&mut boot, live_pad),
            Some(l) => {
                let out = boot.frame();
                l.after(__t0.elapsed());
                out
            }
            None => boot.frame(),
        };
        if let (Some(h), Some(m)) = (&fight, boot.machine()) {
            sor_machine::fight_log::sample(m, h);
        }
        if let Some(l) = live.as_mut() {
            l.after(&mut boot, __t0.elapsed());
            if let Some(h) = &coop {
                l.views(&mut h.lock().expect("coop"));
            }
        }
        if sor_machine::tick_log::on() {
            let ms = __t0.elapsed().as_secs_f64() * 1000.0;
            let at = __t0.saturating_duration_since(t0).as_secs_f64() * 1000.0;
            if let Some(m) = boot.machine() {
                sor_machine::tick_log::note(m, out.native.as_ref().map(|n| &n.0), f, at, ms);
            }
        }
        // Per tick: host time, disc sectors read, whether a fast
        // transition could run ahead (see sor_machine::transition).
        if std::env::var_os("SOR_LOAD_LOG").is_some() {
            use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
            static LAST: AtomicU64 = AtomicU64::new(0);
            let us = __t0.elapsed().as_micros() as u64;
            if let Some(m) = boot.machine() {
                let s = m.plat.cdvd.sectors_read;
                let d = s - LAST.swap(s, Relaxed);
                let cov = sor_machine::transition::covered(m);
                println!("LOADLOG f{f} us {us} sectors {d} covered {}", cov as u8);
            }
        }
        if std::env::var_os("SOR_FRAME_TIME").is_some() {
            use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
            static SUM: AtomicU64 = AtomicU64::new(0);
            static MAX: AtomicU64 = AtomicU64::new(0);
            let us = __t0.elapsed().as_micros() as u64;
            SUM.fetch_add(us, Relaxed);
            MAX.fetch_max(us, Relaxed);
            if (f + 1) % 100 == 0 {
                eprintln!("FRAMETIME f{f}: avg {:.2} ms max {:.2} ms", SUM.swap(0, Relaxed) as f64 / 100_000.0, MAX.swap(0, Relaxed) as f64 / 1000.0);
            }
        }
        if catalog && f == std::env::var("SOR_CAT_AT").ok().and_then(|v| v.parse().ok()).unwrap_or(1100) {
            if let Some(m) = boot.machine() {
                let (areas, _) = sor_machine::debug::catalog(m);
                for a in &areas {
                    println!("AREA {:03x} sections {}", a.area, a.sections.len());
                    for s in &a.sections {
                        println!("  SECTION {:03x} scene {}..{:?} wp {} om {} em {}", a.area, s.scene, s.last, s.wp_set, s.om_set, s.em_set);
                    }
                }
                for c in 0..48u8 {
                    println!("CHAPTER {c} {:?}", sor_machine::debug::chapter_name(m, c));
                }
            }
        }
        if let Ok(v) = std::env::var("SOR_MSG_DUMP") {
            if v.split(',').any(|x| x.parse::<u64>().ok() == Some(f as u64)) {
                if let Some(m) = boot.machine() {
                    for (l, no, s) in sor_machine::debug::loaded_messages(m) {
                        println!("MSG {l} {no}: {s}");
                    }
                }
            }
        }
        // SOR_ARENA_CATALOG=F[,F..]: what the loaded area could place.
        if let Ok(v) = std::env::var("SOR_ARENA_CATALOG") {
            if v.split(',').any(|x| x.parse::<u64>().ok() == Some(f as u64)) {
                if let Some(m) = boot.machine() {
                    let t = sor_machine::arena_catalog::tables_of(m);
                    for (k, l) in [("FIGHTER", &t.fighters), ("OBJECT", &t.objects), ("WEAPON", &t.weapons)] {
                        for e in l {
                            let hex: String = e.bytes.iter().map(|b| format!("{b:02x}")).collect();
                            println!("CAT {k} f{} l{} {hex} at {:?}", e.file, e.level, e.spots);
                        }
                    }
                }
            }
        }
        if let Ok(v) = std::env::var("SOR_WORK_DUMP") {
            if v.split(',').any(|x| x.parse::<u64>().ok() == Some(f as u64)) {
                if let Some(m) = boot.machine() {
                    let r32 = |m: &mut sor_machine::Machine, a: u32| {
                        u32::from_le_bytes([0, 1, 2, 3].map(|i| m.ram.rd(a + i)))
                    };
                    let area = r32(m, 0x4be2e8) & 0xffff;
                    println!("WORKS f{f} area {area:03x} gold {:?}", (0..4).map(|i| r32(m, 0x551c00 + i * 4)).collect::<Vec<_>>());
                    let brk: Vec<u32> = (0..16).map(|i| r32(m, 0x552264 + i * 4)).collect();
                    println!("BREAK {brk:08x?}");
                    for l in 0..16u32 {
                        let mut p = r32(m, 0x4e69e0 + l * 4);
                        let mut n = 0;
                        while p != 0 && n < 4096 {
                            let w = r32(m, p + 4);
                            if w != 0 {
                                let b = |m: &mut sor_machine::Machine, o: u32| m.ram.rd(w + o);
                                let gf = u16::from_le_bytes([b(m, 0x6b0), b(m, 0x6b1)]);
                                println!(
                                    "W l{l} {w:08x} id {:02x} k{:02x} f{:02x} item {:02x}x{} get {gf:x} vt {:08x}",
                                    b(m, 2), b(m, 1), b(m, 0), b(m, 0x696), b(m, 0x697), r32(m, w + 0x4)
                                );
                            }
                            p = r32(m, p);
                            n += 1;
                        }
                    }
                }
            }
        }
        if let Ok(v) = std::env::var("SOR_WHO_WROTE") {
            if let Some(m) = boot.machine() {
                if let Some(w) = m.writers.as_ref() {
                    for a in v.split(',').filter_map(|x| u32::from_str_radix(x.trim_start_matches("0x"), 16).ok()) {
                        let site = w.at(a);
                        if site != 0 && f % 50 == 0 {
                            println!("f{f} WROTE {a:x} by {:x?}", w.path(site));
                        }
                    }
                }
            }
        }
        if let Some(h) = &travel_h {
            let mut c = h.lock().expect("travel");
            for n in c.notes.drain(..) {
                print!("f{f} {n}");
            }
            if c.answer.is_none() {
                if let Some(r) = &c.open {
                    for (i, p) in r.places.iter().enumerate() {
                        println!("f{f} TRAVEL PLACE {i}: {:03x} name {} \"{}\"{}", p.area, p.name_no, p.name, if p.here { " (here)" } else { "" });
                    }
                    let a = match travel_answer.parse::<usize>() {
                        Ok(i) => sor_machine::travel::Answer::Go(i),
                        Err(_) => sor_machine::travel::Answer::Stay,
                    };
                    println!("f{f} TRAVEL ANSWER {a:?} (stay = {:?})", r.stay());
                    if std::env::var_os("SOR_TRAVEL_NAMES").is_some() {
                        if let Some(m) = boot.machine() {
                            for l in 0u32..16 {
                                for no in 0..16u32 {
                                    if let Some(t) = sor_machine::debug::message(m, l, no) {
                                        println!("TRAVEL NAME list {l} no {no}: {t}");
                                    }
                                }
                            }
                        }
                    }
                    c.answer = Some(a);
                }
            }
        }
        if let Some(h) = &oct {
            let mut c = h.lock().expect("octavian");
            for n in c.notes.drain(..) {
                print!("f{f} {n}");
            }
            if let Some(m) = c.recap.take() {
                println!("f{f} OCTAVIAN RECAP {}", m.id);
            }
        }
        if let Some(l) = &story {
            for n in l.lock().expect("story").drain(..) {
                println!("f{f} {n}");
            }
            if let Some(m) = boot.machine() {
                let g = 0x4be200usize;
                let mut st: Vec<u8> = Vec::new();
                for (a, n) in [(g + 0xe0, 2), (g + 0xe8, 2), (g + 0xf4, 1), (g + 0xf8, 2), (g + 0xfd, 7), (g + 0x10b, 1), (g + 0x118, 1), (0x552668usize, 2)] {
                    st.extend_from_slice(&m.ram.main[a..a + n]);
                }
                if st != story_state {
                    let i = sor_machine::debug::info(m);
                    println!("f{f} STATE area {:03x} door {} scene {} jump {:?} type/kind/mission/story/memo/fight {:?} chapter {} game_id {} pl {:?} {:?}", i.area, i.door, i.scene, &st[5..7], &st[7..14], i.chapter, st[15], &st[16..18], i.chapter_name);
                    story_state = st;
                }
            }
        }
        if let (Some(h), Some(m)) = (&vr_phys, boot.machine()) {
            vrt.step(m, h, f, vr_sword_test, vr_grab_test, vr_units);
        }
        if let Some(h) = &parry {
            if parry_ext.contains(&f) {
                h.press(0);
            }
            for l in h.take_log() {
                println!("f{f} PARRY {l}");
            }
            if parry_log > 0 && f % parry_log == 0 {
                if let Some(m) = boot.machine() {
                    let rd = |m: &sor_machine::Machine, a: u32, n: u32| (0..n).fold(0u64, |v, i| v | (m.ram.main[((a + i) & 0x1ff_ffff) as usize] as u64) << (8 * i));
                    let w = rd(m, sor_machine::coop::PLAYER_SLOTS, 4) as u32;
                    if w != 0 {
                        let hw = rd(m, w + 0x434, 4) as u32;
                        let (aa, da) = if hw != 0 { (rd(m, hw + 0x70, 8), rd(m, hw + 0x78, 8)) } else { (0, 0) };
                        let wl = |o: u32| { let p = rd(m, w + o, 4) as u32; if p != 0 { rd(m, p + 0x382, 2) as i16 } else { -9 } };
                        println!("f{f} PL hp{} rno{:08x} pad{:08x} guard{} atk{aa:016x} dmg{da:016x} wep{}/{} parried {} windows {}", rd(m, w + 0x382, 2) as i16, (rd(m, w + 0x14, 4) as u32).swap_bytes(), rd(m, w + 0x7ec, 4), rd(m, w + 0x4c9, 1) as i8, wl(0x51c), wl(0x520), h.parried(), h.windows());
                    }
                }
            }
        }
        if let Some(h) = &teams {
            for l in sor_machine::team_fights::lock(h).log.drain(..) {
                println!("f{f} {l}");
            }
        }
        if let Some(h) = &coop_stats {
            for l in h.lock().expect("stats").log.drain(..) {
                println!("f{f} {l}");
            }
        }
        if let Some(h) = &trial {
            for l in h.lock().expect("trial").log.drain(..) {
                println!("f{f} {l}");
            }
        }
        if let Some(h) = &maker {
            let mut s = sor_machine::arena_maker::lock(h);
            for l in s.log.drain(..) {
                println!("f{f} {l}");
            }
            if f % 300 == 0 {
                println!("f{f} MAKER {:?} wave {} foes {} champions {} clock {} missing {} loaded F{:x?} W{:x?} O{:x?}", s.phase, s.wave, s.foes, s.champions, s.clock, s.missing, s.loaded.fighters, s.loaded.weapons, s.loaded.objects);
            }
        }
        if let Some(h) = &mix {
            for l in sor_machine::arena_mix::lock(h).log.drain(..) {
                println!("f{f} {l}");
            }
        }
        if let Some(h) = &coop_mode {
            for l in h.lock().expect("mode").log.drain(..) {
                println!("f{f} {l}");
            }
            // SOR_COOP_CLEAR=F (test): at frame F the enemy manager's die
            // counts are set to its placed counts (as if all fell), to
            // check what the arena does next.
            if std::env::var("SOR_COOP_CLEAR").ok().and_then(|v| v.parse::<u64>().ok()) == Some(f) {
                if let Some(m) = boot.machine() {
                    for t in 0..6u32 {
                        for i in 0..4u32 { let b = m.ram.rd(0x4e7ce0 + 0x274 + 4 * t + i); m.ram.wr(0x4e7ce0 + 0x28c + 4 * t + i, b); }
                    }
                    println!("f{f} COOP-CLEAR");
                }
            }
            // SOR_COOP_HUNT=N (test): every N frames player 1 is put next
            // to a standing gladiator, so mashed attacks clear the waves.
            if let Some(n) = std::env::var("SOR_COOP_HUNT").ok().and_then(|v| v.parse::<u64>().ok()) {
                if n > 0 && f % n == 0 {
                    boot.machine().map(|m| sor_machine::debug::hunt(m, None, 0));
                }
            }
        }
        if let Some(h) = &week {
            use sor_machine::weekly::Phase;
            let mut s = sor_machine::weekly::lock(h);
            for l in std::mem::take(&mut s.log) {
                println!("f{f} {l}");
            }
            // SOR_WEEK_HUNT=N: as SOR_COOP_HUNT, player 1 mortal.
            // SOR_WEEK_TRIES=N (default 1): falls are tried again.
            let n = rush_env("SOR_WEEK_HUNT").unwrap_or(0) as u64;
            if n > 0 && f % n == 0 && s.phase == Phase::Fight {
                let foes = maker.as_ref().map(|h| sor_machine::arena_maker::lock(h).foe_works());
                boot.machine().map(|m| sor_machine::debug::hunt(m, foes.as_deref(), f / n));
                if f % 600 < n {
                    let life = boot.machine().map_or(0, |m| {
                        let p = (0..4).fold(0u32, |v, i| v | (m.ram.rd(sor_machine::coop::PLAYER_SLOTS + i) as u32) << (8 * i));
                        i16::from_le_bytes([m.ram.rd(p + 0x382), m.ram.rd(p + 0x383)])
                    });
                    println!("f{f} WEEK life {life}");
                }
            }
            let over = matches!(s.phase, Phase::Won | Phase::Fell);
            week_over = if over { week_over + 1 } else { 0 };
            if s.phase == Phase::Fell && week_over == 200 && s.tries < rush_env("SOR_WEEK_TRIES").unwrap_or(1) {
                s.again();
            } else if week_over == 300 {
                println!("f{f} WEEK done");
                break;
            }
        }
        if let Some(h) = &rush {
            let mut s = sor_machine::boss_rush::lock(h);
            for l in std::mem::take(&mut s.log) {
                println!("f{f} {l} [clock {} falls {}]", sor_machine::boss_rush::clock_text(s.clock), s.falls);
            }
        }
        if let Some(h) = &coop_title {
            let mut t = h.lock().expect("title");
            for l in t.log.drain(..) {
                println!("f{f} {l}");
            }
            if std::mem::take(&mut t.chosen) {
                println!("f{f} COOP-TITLE chosen");
            }
            if std::mem::take(&mut t.cheats_chosen) {
                println!("f{f} CHEATS-TITLE chosen");
            }
            if t.line.is_some() || t.cheats_line.is_some() {
                let k = (t.line, t.cheats_line);
                if f % 50 == 0 {
                    println!("f{f} TITLE-LINES coop {:?} cheats {:?}", k.0, k.1);
                }
            }
            // SOR_COOP_PICK=F (test): at frame F the host picks a mode
            // (New Game, as the co-op screen does).
            if std::env::var("SOR_COOP_PICK").ok().and_then(|v| v.parse::<u64>().ok()) == Some(f) {
                t.pick_new_game = true;
                println!("f{f} COOP-TITLE pick new game");
            }
        }
        if let Some(h) = &coop {
            for &(lf, lp, lv) in &coop_life {
                if lf == f {
                    if let Some(m) = boot.machine() {
                        let a = sor_machine::coop::PLAYER_SLOTS + 4 * (lp - 1);
                        let w = (0..4).fold(0u32, |v, i| v | (m.ram.rd(a + i) as u32) << (8 * i));
                        if w != 0 { m.ram.wr(w + sor_machine::coop::LIFE, lv as u16 as u8); m.ram.wr(w + sor_machine::coop::LIFE + 1, (lv as u16 >> 8) as u8); println!("f{f} COOP-LIFE P{lp} = {lv}"); }
                    }
                }
            }
            for &(tf, tp, tq) in &coop_tp {
                if tf == f {
                    if let Some(m) = boot.machine() {
                        let slot = |m: &mut sor_machine::Machine, p: u32| { let a = sor_machine::coop::PLAYER_SLOTS + 4 * (p - 1); (0..4).fold(0u32, |v, i| v | (m.ram.rd(a + i) as u32) << (8 * i)) };
                        let (w, q) = (slot(m, tp), slot(m, tq));
                        if w != 0 && q != 0 {
                            for base in [0x90u32, 0xa0, 0x390] {
                                for i in 0..12u32 { let b = m.ram.rd(q + 0x90 + i); m.ram.wr(w + base + i, b); }
                                let x = f32::from_bits((0..4).fold(0u32, |v, i| v | (m.ram.rd(w + base + i) as u32) << (8 * i))) + std::env::var("SOR_COOP_TP_DX").ok().and_then(|v| v.parse::<f32>().ok()).unwrap_or(60.0);
                                for (i, b) in x.to_bits().to_le_bytes().into_iter().enumerate() { m.ram.wr(w + base + i as u32, b); }
                            }
                            println!("f{f} COOP-TP P{tp} beside P{tq}");
                        }
                    }
                }
            }
            for l in h.lock().expect("coop").log.drain(..) {
                println!("f{f} {l}");
            }
            if coop_log > 0 && f % coop_log == 0 {
                if let Some(m) = boot.machine() {
                    let rd = |m: &mut sor_machine::Machine, a: u32, n: u32| (0..n).fold(0u32, |v, i| v | (m.ram.rd(a + i) as u32) << (8 * i));
                    let mut parts = Vec::new();
                    for s in 0..4u32 {
                        let w = rd(m, sor_machine::coop::PLAYER_SLOTS + 4 * s, 4);
                        if w == 0 { continue; }
                        let (x, y, z) = (f32::from_bits(rd(m, w + 0x90, 4)), f32::from_bits(rd(m, w + 0x94, 4)), f32::from_bits(rd(m, w + 0x98, 4)));
                        parts.push(format!("P{}:{w:x} act{} pad{} hp{} rno{:08x} t{} @({x:.0},{y:.0},{z:.0})", s + 1, rd(m, w, 1), rd(m, w + sor_machine::coop::PAD_NO, 1), rd(m, w + sor_machine::coop::LIFE, 2) as i16, rd(m, w + 0x14, 4).swap_bytes(), rd(m, w + 0x270, 2) as i16));
                    }
                    if std::env::var_os("SOR_COOP_PADS").is_some() { println!("PADS {:?}", m.plat.pads.ports.iter().map(|p| (p.open, p.input.0.connected, p.main_mode)).collect::<Vec<_>>()); }
                    { let st = h.lock().expect("coop"); println!("COOP-STATS swaps {} enemy calls {}", st.swaps, st.enemy_calls); }
                    println!("COOP f{f}: num {} {}", rd(m, sor_machine::coop::PLAYER_NUM, 1) as i8, parts.join(" "));
                }
            }
        }
        if cheat_log > 0 && f % cheat_log == 0 {
            if let (Some(h), Some(m)) = (&cheats, boot.machine()) {
                let rd = |m: &mut sor_machine::Machine, a: u32, n: u32| (0..n).fold(0u32, |v, i| v | (m.ram.rd(a + i) as u32) << (8 * i));
                let flag = rd(m, sor_machine::cheats::FLAG_WORD, 4);
                let p1 = rd(m, sor_machine::coop::PLAYER_SLOTS, 4);
                let (hp, max) = if p1 != 0 { (rd(m, p1 + 0x382, 2) as i16, rd(m, p1 + 0x380, 2) as i16) } else { (0, 0) };
                let meter = rd(m, 0x4fe920 + 0xc98, 4) as i32;
                let aud = rd(m, 0x4fe920 + 0xc54, 1);
                let (healed, filled) = { let c = sor_machine::cheats::lock(h); (c.healed, c.filled) };
                println!("CHEATS f{f}: flags {:03x} p1 hp {hp}/{max} crowd {meter} state {aud} healed {healed} filled {filled} alive {}", flag & 0xfff, sor_machine::enemies::alive_in(m));
            }
        }
        if enemy_log.is_some_and(|n| n > 0 && f % n == 0) {
            if let Some(m) = boot.machine() {
                let alive = sor_machine::enemies::alive_in(m);
                let st = enemy_stats.as_ref().map(|s| *s.lock().expect("enemies"));
                println!("ENEMIES f{f}: alive {alive} {st:?}");
                for (name, head) in [("em", sor_machine::enemies::EM_LIST), ("npc", sor_machine::enemies::WORK_MAN + 8)] {
                    let l = sor_machine::enemies::works_in(m, head);
                    let mut parts = Vec::new();
                    for w in &l {
                        let rd = |m: &mut sor_machine::Machine, a: u32, n: u32| (0..n).fold(0u32, |v, i| v | (m.ram.rd(a + i) as u32) << (8 * i));
                        let life = w.4;
                        let (x, z) = (f32::from_bits(rd(m, w.0 + 0x90, 4)), f32::from_bits(rd(m, w.0 + 0x98, 4)));
                        let t = rd(m, w.0 + sor_machine::coop::TARGET, 4);
                        parts.push(format!("{:x}:id{:02x}/f{:02x}/g{}/hp{life}@({x:.0},{z:.0})>{t:x}", w.0, w.1, w.2, w.3));
                    }
                    println!("  {name}: {}", parts.join(" "));
                }
            }
        }
        if let Some(q) = &hap_q {
            for e in std::mem::take(&mut *q.lock().expect("haptics")) {
                println!("HAPTICS f{f}: pad {} {:?} size {} weapon class {} id {}", e.pad, e.kind, e.size, e.weapon.class, e.weapon.id);
            }
        }
        if let Some(h) = &dbg {
            for n in h.lock().expect("debug").notes.drain(..) {
                print!("{n}");
            }
        }
        if let Some(h) = &diff {
            if let Some(l) = h.lock().expect("difficulty").chosen.take() {
                let game = boot.machine().map(|m| m.ram.rd(sor_machine::difficulty::GAME_LEVEL));
                println!("DIFFICULTY f{f}: chose {} (game byte {game:?})", l.name());
            }
        }
        if let Some(m) = boot.machine() {
            for &(addr, len, from, to, every) in &peeks {
                if from <= f && f <= to && (f - from) % every == 0 {
                    let a = (addr & 0x01ff_ffff) as usize;
                    let bytes = m.ram.main.get(a..a + len).unwrap_or(&[]);
                    let hex: Vec<String> = bytes.iter().map(|b| format!("{b:02x}")).collect();
                    println!("PEEK f{f} {addr:08x}: {}", hex.join(" "));
                }
            }
        }
        packets += out.packets.len();
        packet_bytes += out.packets.iter().map(|p| p.data.len()).sum::<usize>();
        for l in &out.log {
            print!("[game] {l}");
            if !l.ends_with('\n') {
                println!();
            }
        }
        if boot.state != RunState::Running {
            break;
        }
        let missed: Vec<u32> = reads.lock().expect("reads").iter().filter(|r| !r.1).map(|r| r.0).collect();
        if !missed.is_empty() {
            println!("MISSING-SECTORS {}", missed[0]);
            break;
        }
        if std::env::var_os("SOR_PAGE_DIFF").is_some() {
            if let Some(m) = boot.machine() {
                let cur = &m.ram.main;
                if prev_ram.len() == cur.len() {
                    let n = cur.chunks(4096).zip(prev_ram.chunks(4096)).filter(|(a, b)| a != b).count();
                    let fp = m.ram.frame_pages().len();
                    println!("PAGEDIFF f{f} main {n} pages, frame pages {fp}");
                }
                prev_ram = cur.clone();
            }
        }
        if snap_test.is_some() || hash_log.is_some() || taken.is_some() {
            let h = frame_hash(&mut boot, &out);
            if hash_log.is_some() {
                if std::env::var_os("SOR_HASH_SPLIT").is_some() {
                    // `f all ram out`: RAM alone and the frame's GS output alone
                    // (with the PS2 path: the picture), e.g. to find when a
                    // press first changes the game and then the picture.
                    use std::hash::Hasher;
                    let mut r = std::collections::hash_map::DefaultHasher::new();
                    if let Some(m) = boot.machine() {
                        r.write(&m.ram.main);
                    }
                    let mut o = std::collections::hash_map::DefaultHasher::new();
                    for p in &out.packets {
                        o.write(&p.data);
                    }
                    hashes_out += &format!("{f} {h:016x} {:016x} {:016x}\n", r.finish(), o.finish());
                } else {
                    hashes_out += &format!("{f} {h:016x}\n");
                }
            }
            if let Some((s, _)) = &taken {
                if f > *s && std::env::var_os("SOR_DIFF").map_or(f == *s + 1, |_| true) {
                    let ram = boot.machine().map(|m| m.ram.main.clone()).unwrap_or_default();
                    let sum = (out.packets.len(), out.packets.iter().map(|p| p.data.len()).sum::<usize>(), out.writes.len());
                    if !replaying {
                        first_rams.push((ram, sum, out.packets.iter().map(|p| p.data.clone()).collect::<Vec<_>>(), out.writes.clone()));
                    } else if let Some((r0, s0, p0, w0)) = first_rams.get((f - *s - 1) as usize) {
                        if r0 == &ram && p0.iter().zip(&out.packets).all(|(a, b)| a == &b.data) && w0 == &out.writes {
                            println!("DIFF frame {f}: same");
                        } else {
                        println!("DIFF frame {f}");
                        for (i, (a, b)) in p0.iter().zip(&out.packets).enumerate() {
                            if a != &b.data {
                                let k = a.iter().zip(&b.data).position(|(x, y)| x != y).unwrap_or(a.len().min(b.data.len()));
                                println!("DIFF packet {i} ({:?}) len {} vs {} first byte diff at {k}", b.channel, a.len(), b.data.len());
                            }
                        }
                        if w0 != &out.writes {
                            for (i, (a, b)) in w0.iter().zip(&out.writes).enumerate() {
                                if a != b { println!("DIFF write {i}: {a:x?} vs {b:x?}"); break; }
                            }
                        }
                        println!("DIFF out first {s0:?} second {sum:?}");
                        let mut i = 0;
                        let mut shown = 0;
                        while i < ram.len() && shown < 40 {
                            if ram[i] != r0[i] {
                                let st = i;
                                while i < ram.len() && ram[i] != r0[i] { i += 1; }
                                let a: Vec<String> = r0[st..i.min(st + 16)].iter().map(|b| format!("{b:02x}")).collect();
                                let b: Vec<String> = ram[st..i.min(st + 16)].iter().map(|b| format!("{b:02x}")).collect();
                                println!("DIFF {st:08x}+{}: {} | {}", i - st, a.join(""), b.join(""));
                                shown += 1;
                            }
                            i += 1;
                        }
                        }
                    }
                }
                if f > *s {
                    if replaying { second_hashes.push(h) } else { first_hashes.push(h) }
                }
            }
        }
        if let Some((_, p)) = ram_at.as_ref().filter(|r| r.0 == f) {
            let ram = boot.machine().map(|m| m.ram.main.clone()).unwrap_or_default();
            std::fs::write(p, ram).unwrap_or_else(|e| die(&format!("{}: {e}", p.display())));
        }
        if let Some((_, p)) = ram_diff.as_ref().filter(|r| r.0 == f) {
            let other = std::fs::read(p).unwrap_or_else(|e| die(&format!("{}: {e}", p.display())));
            if let Some(m) = boot.machine() {
                let name = |a: u32| sor_machine::port_name(a).map_or(format!("{a:x}"), |n| n.to_string());
                for (at, n) in sor_machine::rate_test::differences(&other, &m.ram.main, 60) {
                    let by = m.writers.as_ref().map(|w| w.path(w.at(at))).unwrap_or_default();
                    let by: Vec<String> = by.iter().filter(|&&a| a != 0).map(|&a| name(a)).collect();
                    println!("RAMDIFF f{f} {at:08x}+{n}: last written by {}", if by.is_empty() { "?".into() } else { by.join(" < ") });
                }
            }
        }
        if let Some(r) = &mut rate {
            let n = f - rate_from;
            r.step(&mut boot, n, &|a| match &pads_file {
                Some(p) => p.at(n, a),
                // Scripted presses change half way between two steps.
                None => pad_at(if a < 0.5 { f } else { f + 1 }),
            });
        }
        if taken.is_none() && snap_at.is_some_and(|a| f >= a) {
            match boot.snapshot() {
                Ok(data) => {
                    println!("SNAPSHOT taken after frame {f}: {} bytes", data.len());
                    if let Some(p) = &snap_out {
                        std::fs::write(p, &data).unwrap_or_else(|e| die(&format!("{}: {e}", p.display())));
                    }
                    taken = Some((f, data));
                }
                Err(why) => {
                    if why != last_reason {
                        println!("SNAPSHOT not at frame {f}: {why}");
                        last_reason = why;
                    }
                }
            }
        }
        if let (Some(k), Some((s, data))) = (snap_test, &taken) {
            if !replaying && f == s + k {
                let t = std::time::Instant::now();
                boot.restore(data).unwrap_or_else(|e| die(&format!("snapshot restore: {e}")));
                println!("SNAPSHOT restored in {:.1} ms; replaying frames {}..={}", t.elapsed().as_secs_f64() * 1e3, s + 1, s + k);
                replaying = true;
                f = s + 1;
                continue;
            }
            if replaying && f == s + k {
                let bad = first_hashes.iter().zip(&second_hashes).position(|(a, b)| a != b);
                match bad {
                    None if first_hashes.len() == second_hashes.len() => {
                        println!("SNAPSHOT-TEST PASS: {} frames identical after reload", k)
                    }
                    None => println!("SNAPSHOT-TEST FAIL: {} vs {} frames", first_hashes.len(), second_hashes.len()),
                    Some(i) => println!("SNAPSHOT-TEST FAIL: first difference at frame {}", s + 1 + i as u64),
                }
                break;
            }
        }
        if let Some((k, every)) = rewind_test {
            let h = frame_hash(&mut boot, &out);
            match rw_hash.get(&f) {
                Some(&h0) if h0 == h => rw_ok += 1,
                Some(_) => {
                    rw_bad += 1;
                    println!("REWIND-TEST frame {f} differs after a rewind");
                    if rw_bad > 5 {
                        break;
                    }
                }
                None => {
                    rw_hash.insert(f, h);
                }
            }
            // Saved twice now and then, as GGRS does when it holds a frame.
            if f % 3 == 0 && std::env::var_os("SOR_REWIND_PERTURB").is_some() {
                let _ = rw.save(&mut boot);
            }
            match rw.save(&mut boot) {
                Ok(()) => {
                    if std::env::var_os("SOR_REWIND_SUM").is_some() {
                        if let Some(m) = boot.machine() {
                            let full = sor_machine::rewind::ram_checksum(&m.ram.main);
                            if full != rw.checksum() {
                                println!("REWIND-TEST checksum wrong after frame {f}: {full:016x} vs {:016x}", rw.checksum());
                            }
                        }
                    }
                    rw_key.insert(f, boot.frames);
                    rw_saves += 1;
                    rw_save_us += rw.stats.save_us;
                    rw_pages += rw.stats.save_pages;
                }
                Err(e) => {
                    if e != rw_last {
                        println!("REWIND no point after frame {f}: {e}");
                        rw_last = e;
                    }
                }
            }
            if f >= rw_next && f >= k {
                let t = f - k;
                if let Some(&key) = rw_key.get(&t).filter(|&&key| rw.frames().any(|x| x == key)) {
                    rw.load(&mut boot, key).unwrap_or_else(|e| die(&format!("rewind: {e}")));
                    // SOR_REWIND_PERTURB=1: first play the K frames with
                    // other (made-up) input, then go back again: a write
                    // the rewind missed now shows as a difference.
                    if std::env::var_os("SOR_REWIND_PERTURB").is_some() {
                        let mut x = f.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
                        for _ in 0..k {
                            x ^= x << 13;
                            x ^= x >> 7;
                            x ^= x << 17;
                            if let Some(m) = boot.machine() {
                                let b = (x as u16) & 0x00f0 | if x & 0x100 != 0 { 0x4000 } else { 0 };
                                m.plat.pads.set_input(0, sor_platform::pad::PadInput { buttons: b, sticks: [0x80, 0x80, (x >> 20) as u8, (x >> 28) as u8], ..Default::default() });
                                if m.plat.pads.tap[0].input.0.connected {
                                    m.plat.pads.set_player_input(1, sor_platform::pad::PadInput { buttons: (x >> 40) as u16 & 0x00f0, ..Default::default() });
                                }
                            }
                            boot.frame();
                        }
                        rw.load(&mut boot, key).unwrap_or_else(|e| die(&format!("rewind: {e}")));
                    }
                    // SOR_REWIND_RESAVE=1: save again right after going
                    // back, before any thread has run (GGRS does this).
                    if std::env::var_os("SOR_REWIND_RESAVE").is_some() {
                        let _ = rw.save(&mut boot);
                        rw_key.insert(t, boot.frames);
                    }
                    rw_loads += 1;
                    rw_load_us += rw.stats.load_us;
                    rw_load_pages += rw.stats.load_pages;
                    rw_next = f + every;
                    f = t + 1;
                    continue;
                }
            }
        }
        f += 1;
    }
    if let Some(r) = &rate {
        print!("{}", r.report());
        if let Some(p) = &rate_log {
            std::fs::write(p, r.log()).unwrap_or_else(|e| die(&format!("{}: {e}", p.display())));
        }
    }
    if rewind_test.is_some() {
        let n = rw_saves.max(1);
        let l = rw_loads.max(1);
        println!(
            "REWIND-TEST {}: {rw_ok} replayed frames identical, {rw_bad} differ; {rw_saves} points (avg {:.0} us, {:.0} pages), {rw_loads} rewinds (avg {:.0} us, {:.0} pages)",
            if rw_bad == 0 && rw_loads > 0 { "PASS" } else { "FAIL" },
            rw_save_us as f64 / n as f64,
            rw_pages as f64 / n as f64,
            rw_load_us as f64 / l as f64,
            rw_load_pages as f64 / l as f64
        );
    }
    if let Some(p) = &hash_log {
        let _ = std::fs::write(p, hashes_out);
    }
    sor_machine::tick_log::flush();
    let secs = t0.elapsed().as_secs_f64();
    if let (Some(h), Some(p)) = (&fight, &fight_log) {
        std::fs::write(p, sor_machine::fight_log::lock(h).lines.join("\n") + "\n").unwrap_or_else(|e| die(&format!("--fight-log: {e}")));
    }
    println!("--- {} frames in {secs:.2}s; state {:?}", boot.frames, boot.state);
    if let Some((_, n)) = &arena_tips {
        println!("ARENA-TIPS kept closed: {}", n.load(std::sync::atomic::Ordering::Relaxed));
    }
    println!("GS/VIF packets: {packets}, {packet_bytes} bytes");
    if let Some(m) = boot.machine() {
        let k = &m.plat.kernel;
        println!("threads:");
        for (id, t) in &k.threads {
            println!("  {id}: entry {} pri {} {:?} {:?}", describe(t.param.entry), t.priority, t.status, t.wait);
        }
        let r = &m.report;
        println!("guest calls: {}, distinct functions: {}", r.calls, r.seen.len());
        println!("unported calls: {}", r.unported.len());
        for (a, n) in &r.unported {
            println!("  {} x{n}", describe(*a));
        }
        println!("unverified ports run: {}", r.unverified.len());
        for (a, (n, s)) in &r.unverified {
            println!("  {a:#x} {n}: {s}");
        }
        println!("platform stubs used: {}", r.stubs.len());
        for (a, n) in &r.stubs {
            println!("  {} x{n}", describe(*a));
        }
        if diff.is_some() {
            let cur = sor_machine::difficulty::current(m);
            let act = sor_machine::difficulty::read_active(m);
            println!("difficulty: {:?}, PC block {:?}", cur.map(|l| l.name()), act);
            if let Some(h) = &m.hooks {
                let mut c: Vec<_> = h.counts.iter().collect();
                c.sort();
                println!("difficulty hook calls: {}", c.iter().map(|(a, n)| format!("{a:#x} x{n}")).collect::<Vec<_>>().join(", "));
            }
        }
        println!("memory faults: {} {:x?}", m.ram.fault_count, &m.ram.faults[..m.ram.faults.len().min(8)]);
        if let Some(l) = guard_sight {
            println!("guard sight {}: {} sight tests scaled", l.as_str(), sor_machine::guard_sight::scaled_calls());
        }
        if let Some(p) = dump_ram {
            let _ = std::fs::write(p, &m.ram.main);
        }
    }
    if let Some(p) = reads_out {
        let r = reads.lock().expect("reads");
        // Sorted, merged runs: "start count" per line.
        let mut lsns: Vec<u32> = r.iter().map(|(l, _)| *l).collect();
        lsns.sort_unstable();
        lsns.dedup();
        let mut text = String::new();
        let mut i = 0;
        while i < lsns.len() {
            let mut j = i;
            while j + 1 < lsns.len() && lsns[j + 1] == lsns[j] + 1 {
                j += 1;
            }
            text += &format!("{} {}\n", lsns[i], j - i + 1);
            i = j + 1;
        }
        let _ = std::fs::write(p, text);
    }
    let missing = reads.lock().expect("reads").iter().filter(|r| !r.1).count();
    println!("disc sector reads: {}, failed: {missing}", reads.lock().expect("reads").len());
}

/// Hash of a frame's result: guest memory and everything sent to the host.
fn frame_hash(boot: &mut sor_machine::Boot, out: &sor_machine::FrameOut) -> u64 {
    use std::hash::Hasher;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    if let Some(m) = boot.machine() {
        h.write(&m.ram.main);
        h.write(&m.ram.spr);
        // SOR_HASH_FRAMES=1: the frame regions (locals of calls) too.
        if std::env::var_os("SOR_HASH_FRAMES").is_some() {
            for (n, p) in m.ram.frame_pages() {
                h.write_u32(n);
                h.write(p);
            }
        }
    }
    // SOR_REWIND_CHAINS_HASH=1: where each thread is parked counts too.
    if std::env::var_os("SOR_REWIND_CHAINS_HASH").is_some() {
        h.write(boot.chains_text().as_bytes());
    }
    // SOR_HASH_NO_PACKETS=1: the game's state alone, without the bytes the
    // DMA capture took (those change by design when the capture leaves out
    // packets the PC renderer does not read, `SOR_DMA_SKIP_OWNED`).
    if std::env::var_os("SOR_HASH_NO_PACKETS").is_none() {
        for p in &out.packets {
            h.write(&p.data);
        }
    }
    for (a, v) in &out.writes {
        h.write_u32(*a);
        h.write_u64(*v);
    }
    h.finish()
}

fn die(msg: &str) -> ! {
    eprintln!("sor-boot: {msg}");
    std::process::exit(1);
}

/// `AREA[:DOOR[:SCENE[:PLAYER]]]`, numbers in hex for the area (as the game's file
/// names), decimal otherwise.
fn parse_place(v: &str) -> sor_machine::debug::Place {
    let mut it = v.split(':');
    let area = u16::from_str_radix(it.next().unwrap_or(""), 16).unwrap_or_else(|_| die("area (hex)"));
    let door = it.next().map_or(0, |d| d.parse().unwrap_or_else(|_| die("door")));
    let scene = it.next().map(|d| d.parse().unwrap_or_else(|_| die("scene")));
    let player = it.next().map(|d| u16::from_str_radix(d, 16).unwrap_or_else(|_| die("player (hex)")));
    sor_machine::debug::Place { area, door, scene, player, ..Default::default() }
}


/// Scripted VR hands for `--vr-sword-test` / `--vr-grab-test`.
#[derive(Default)]
struct VrTest {
    /// Sweep frame, target, direction, side (play space).
    sweep: Option<(u32, [f32; 3], [f32; 3], [f32; 3])>,
    cool: u32,
    lives: std::collections::HashMap<u32, i16>,
    grab: Option<(u32, u64, [f32; 3])>,
    watch: Option<u32>,
}

fn vrt_rd32(m: &sor_machine::Machine, a: u32) -> u32 {
    let a = (a & 0x1ff_ffff) as usize;
    u32::from_le_bytes(m.ram.main[a..a + 4].try_into().unwrap_or([0; 4]))
}
fn vrt_v3(m: &sor_machine::Machine, a: u32) -> [f32; 3] {
    [0u32, 4, 8].map(|o| f32::from_bits(vrt_rd32(m, a + o)))
}
/// The rotation (x, y, z, w) that turns play -Z onto `d`.
fn vrt_q(d: [f32; 3]) -> [f32; 4] {
    let a = [0.0f32, 0.0, -1.0];
    let n = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-6);
    let b = [d[0] / n, d[1] / n, d[2] / n];
    let c = [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let w = 1.0 + a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    if w < 1e-5 {
        return [0.0, 1.0, 0.0, 0.0];
    }
    let l = (c[0] * c[0] + c[1] * c[1] + c[2] * c[2] + w * w).sqrt();
    [c[0] / l, c[1] / l, c[2] / l, w / l]
}

impl VrTest {
    fn enemies(m: &sor_machine::Machine) -> Vec<u32> {
        let mut v = Vec::new();
        for head in [0x4e69e0u32 + 4, 0x4e69e0 + 8] {
            let mut n = vrt_rd32(m, head);
            let mut g = 0;
            while n != 0 && g < 256 {
                let w = vrt_rd32(m, n + 4);
                if w != 0 && !v.contains(&w) {
                    v.push(w);
                }
                n = vrt_rd32(m, n);
                g += 1;
            }
        }
        v
    }

    fn step(&mut self, m: &mut sor_machine::Machine, h: &sor_machine::vr_physical::Handle, f: u64, sword: Option<(u64, u64)>, grab: Option<u64>, units: f32) {
        use sor_machine::vr_physical::{Input, Pose};
        for l in h.take_log() {
            println!("f{f} VRP {l}");
        }
        let life = |m: &sor_machine::Machine, e: u32| (vrt_rd32(m, e + 0x380) >> 16) as u16 as i16;
        for e in Self::enemies(m) {
            let l = life(m, e);
            if let Some(&o) = self.lives.get(&e) {
                if o != l {
                    println!("f{f} VRT enemy {e:x} life {o} -> {l}");
                }
            }
            self.lives.insert(e, l);
        }
        let in_sword = sword.is_some_and(|(a, b)| f >= a && f <= b);
        let in_grab = grab.is_some_and(|a| f >= a);
        if !in_sword && !in_grab {
            return;
        }
        let ident = [0.0, 0.0, 0.0, 1.0];
        let mut right = Pose { pos: [0.25, -0.3, -0.35], rot: ident };
        let mut left = Pose { pos: [-0.25, -0.3, -0.3], rot: ident };
        let mut grip = [0.0f32; 2];
        let w = h.world();
        if in_sword {
            if let Some((k, t, d, s)) = self.sweep {
                let o = 0.6 - 0.1 * k as f32;
                right.pos = [t[0] - d[0] * 0.4 + s[0] * o, t[1], t[2] - d[2] * 0.4 + s[2] * o];
                right.rot = vrt_q(d);
                self.sweep = if k >= 12 { None } else { Some((k + 1, t, d, s)) };
                if k >= 12 {
                    self.cool = 30;
                }
            } else if self.cool > 0 {
                self.cool -= 1;
            } else if let Some(w) = w {
                let near = Self::enemies(m)
                    .into_iter()
                    .filter(|&e| life(m, e) > 0)
                    .map(|e| {
                        let p = vrt_v3(m, e + 0x90);
                        let t = w.to_play([p[0], p[1] + 100.0, p[2]]);
                        (e, t, (t[0] * t[0] + t[2] * t[2]).sqrt())
                    })
                    .filter(|x| x.2.is_finite())
                    .min_by(|a, b| a.2.total_cmp(&b.2));
                if let Some((e, t, d)) = near {
                    if d < 2.2 {
                        let dir = [t[0] / d, 0.0, t[2] / d];
                        let side = [-dir[2], 0.0, dir[0]];
                        println!("f{f} VRT sweep at {e:x} ({d:.2} m, play {:.2},{:.2},{:.2})", t[0], t[1], t[2]);
                        self.sweep = Some((0, t, dir, side));
                    }
                }
            }
        }
        if in_grab {
            if let (None, Some(w)) = (self.grab, w) {
                // The nearest loose prop.
                let mut n = vrt_rd32(m, 0x4e69e0 + 16);
                let mut best: Option<(u32, f32, [f32; 3])> = None;
                while n != 0 {
                    let o = vrt_rd32(m, n + 4);
                    if o != 0 && vrt_rd32(m, o + 0x384) == 0 && matches!(m.ram.main[((o + 0x397) & 0x1ff_ffff) as usize], 0 | 1) {
                        let p = vrt_v3(m, o + 0x90);
                        let t = w.to_play([p[0], p[1] + 8.0, p[2]]);
                        let d = (t[0] * t[0] + t[2] * t[2]).sqrt();
                        if best.is_none_or(|b| d < b.1) {
                            best = Some((o, d, t));
                        }
                    }
                    n = vrt_rd32(m, n);
                }
                if let Some((o, d, t)) = best {
                    println!("f{f} VRT reach for prop {o:x} ({d:.2} m away, play {:.2},{:.2},{:.2}) at {:?}", t[0], t[1], t[2], vrt_v3(m, o + 0x90));
                    self.grab = Some((o, f, t));
                    self.watch = Some(o);
                }
            }
            if let Some((_, f0, t)) = self.grab {
                let k = (f - f0) as f32;
                let start = left.pos;
                let lerp = |a: [f32; 3], b: [f32; 3], x: f32| [a[0] + (b[0] - a[0]) * x, a[1] + (b[1] - a[1]) * x, a[2] + (b[2] - a[2]) * x];
                let lift = [t[0], t[1] + 0.6, t[2]];
                if k < 30.0 {
                    left.pos = lerp(start, t, k / 30.0);
                } else if k < 35.0 {
                    left.pos = t;
                    grip[0] = 1.0;
                } else if k < 55.0 {
                    left.pos = lerp(t, lift, (k - 35.0) / 20.0);
                    grip[0] = 1.0;
                } else if k < 62.0 {
                    let j = (k - 55.0).min(6.0);
                    left.pos = [lift[0], lift[1] + 0.05 * j, lift[2] - 0.12 * j];
                    grip[0] = if k < 61.0 { 1.0 } else { 0.0 };
                } else {
                    left.pos = start;
                }
            }
            if let Some(o) = self.watch {
                if f % 5 == 0 {
                    println!("f{f} VRT prop {o:x} at {:?} status {} holding {}", vrt_v3(m, o + 0x90), m.ram.main[((o + 0x397) & 0x1ff_ffff) as usize] as i8, h.holding(0));
                }
            }
        }
        h.feed(Some(Input { head: None, hands: [Some(left), Some(right)], grip, units_per_metre: units }));
    }
}

