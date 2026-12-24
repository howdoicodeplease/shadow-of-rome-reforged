//! The play test: the real game, started by itself, plays a script of
//! routes through the game (title, New Game, movies, loading screens,
//! town, arena, cell, Endless Arena, back to the title, camera turns,
//! ray tracing on and off) and reports what looked or went wrong, with
//! frames per second measured in the real game. Developer tool:
//!
//!   "Shadow of Rome.exe" --play-test [--out DIR] [--api vulkan|dx12|both]
//!       [--script FILE] [--only NAME,..] [--validation] [--resume]
//!       [--timeout SECS] [--windowed] [--write-script FILE]
//!
//! Every API runs in `OUT/<api>/` with its own copy of the player's
//! settings (`config\`, copied, never linked) and no memory card saves.
//! The game side is `play_test_run` (env `SOR_PLAY_TEST`). A crash or a
//! hang restarts the game at the next route. Results: `OUT/summary.txt`
//! and `OUT/report.html` (pictures of every finding).
//!
//! Script: one command per line, `#` comments, `route NAME` starts a
//! route (one result). Commands:
//!   boot                     the route needs a freshly started game
//!   snap FILE                load a snapshot (path from the game folder)
//!   set TAB/ROW = VALUE      an F1 row (as the settings test names them)
//!   setup NAME               an F1 Setup preset
//!   restore                  every row `set` changed back to its value
//!   wait SECS                let the game run
//!   watch SECS               let it run, checking every picture
//!   sweep SECS               turn the camera right, then back left; the
//!                            lighting must be the same after
//!   perf SECS LABEL          frames per second and 1% lows (no checks)
//!   capture NAME             keep the next steady picture
//!   compare A B              two captures (ray tracing off vs on)
//!   until COND [ARG] SECS [mash BUTTONS EVERY]   wait for COND (else STUCK)
//!   maybe COND [ARG] SECS    the same, no fail when it never comes
//!   press BUTTONS [N]        tap (BUTTONS: CROSS, START, UP, CROSS+UP...)
//!   hold BUTTONS SECS        hold buttons
//!   look X Y SECS            right stick (-1..1)
//!   walk X Y SECS            left stick
//!   menu-first / menu-last   cursor to the first / last row, confirm
//!   title-line               the title's More Modes line, confirm
//!   maker WORDS              Arena Maker: click the button or line that
//!                            begins with WORDS (once it is there)
//!   friend here              the assign screen: a second player, begin
//!   friend online [MODE]     the lobby: begin once a friend is seated (in
//!                            that lobby mode, by number)
//!   maker at X Z             ... or a place on its map
//!   cheat god|onehit on|off  no damage / one-hit kills (debug tools)
//!   hunt on|off              player 1 put next to an enemy now and then
//!   fall on|off              players have 1 life left: the next hit ends it
//!   lose MODE REASON         end the area as a loss (2 0 = fell, 2 3 =
//!                            Octavianus failed, 2 5.. = a reason line)
//!   die                      player 1 falls, as from a deadly blow
//!   warp here|AREA [DOOR]    through the real loading screen
//!   expect-clear             no loading card, mode overlay, menu left
//!   note TEXT
//! Conditions: title, press-start, title-or-press, playing, loading,
//! movie, area HEX, wave N, run-over, modes-open, weekly-page,
//! weekly-card, pause, menu, choice.
//! Pictures are checked during watch/sweep/capture and for 12 s after
//! every load or cutscene (black surfaces, flicker, flashes); a bug report
//! is saved when one is found (3 a route at most).

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::{BufRead as _, Write as _};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::input::btn;

/// The script the test plays unless `--script` names another.
pub const DEFAULT_SCRIPT: &str = include_str!("play_test_script.txt");

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Cond {
    Title,
    PressStart,
    TitleOrPress,
    Playing,
    Loading,
    Movie,
    Area,
    Wave,
    RunOver,
    ModesOpen,
    /// The weekly challenge's page, its end card.
    WeeklyPage,
    WeeklyCard,
    Pause,
    Menu,
    Choice,
    /// Gladiator's Trial: the ability pick card is up.
    TrialPick,
    /// Gladiator's Trial: the run's end card.
    TrialOver,
    /// Boss Rush: the end card.
    RushCard,
    /// The co-op seats screen.
    Assign,
    /// Team Fights: a round has been decided.
    TeamOver,
}

impl Cond {
    fn parse(s: &str) -> Option<(Cond, bool)> {
        Some(match s {
            "title" => (Cond::Title, false),
            "press-start" => (Cond::PressStart, false),
            "title-or-press" => (Cond::TitleOrPress, false),
            "playing" => (Cond::Playing, false),
            "loading" => (Cond::Loading, false),
            "movie" => (Cond::Movie, false),
            "area" => (Cond::Area, true),
            "wave" => (Cond::Wave, true),
            "run-over" => (Cond::RunOver, false),
            "modes-open" => (Cond::ModesOpen, false),
            "weekly-page" => (Cond::WeeklyPage, false),
            "weekly-card" => (Cond::WeeklyCard, false),
            "pause" => (Cond::Pause, false),
            "menu" => (Cond::Menu, false),
            "choice" => (Cond::Choice, false),
            "trial-pick" => (Cond::TrialPick, false),
            "trial-over" => (Cond::TrialOver, false),
            "rush-card" => (Cond::RushCard, false),
            "assign" => (Cond::Assign, false),
            "team-over" => (Cond::TeamOver, false),
            _ => return None,
        })
    }

    pub fn show(&self, arg: Option<u32>) -> String {
        match (self, arg) {
            (Cond::Area, Some(a)) => format!("area 0x{a:x}"),
            (Cond::Wave, Some(w)) => format!("wave {w}"),
            _ => format!("{self:?}").to_lowercase(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Cmd {
    Boot,
    Snap(PathBuf),
    Set(String, String),
    Setup(String),
    Restore,
    Wait(f64),
    Watch(f64),
    Sweep(f64),
    Perf(f64, String),
    Capture(String),
    Compare(String, String),
    Until(Cond, Option<u32>, Option<(u16, f64)>, f64),
    Maybe(Cond, Option<u32>, f64),
    Press(u16, u32),
    Hold(u16, f64),
    Look(f32, f32, f64),
    Walk(f32, f32, f64),
    MenuFirst,
    MenuLast,
    TitleLine,
    Maker(String),
    /// A second player: on the assign screen, or (true) in the lobby.
    Friend(bool, Option<u8>),
    Cheat(String, bool),
    Hunt(bool),
    Fall(bool),
    /// Mode and reason (the game's exit bytes).
    Lose(u8, u8),
    Die,
    Warp(Option<u16>, u8),
    ExpectClear,
    Note(String),
    /// On the More Modes screen: put the cursor on this entry (its
    /// name, any case) and confirm it.
    Mode(String),
    /// On the seats screen: begin with player 1 alone.
    Alone,
}

impl Cmd {
    pub fn show(&self) -> String {
        match self {
            Cmd::Snap(p) => format!("snap {}", p.display()),
            Cmd::Set(k, v) => format!("set {k} = {v}"),
            Cmd::Until(c, a, m, s) => format!("until {} {s} s{}", c.show(*a), m.map(|(b, e)| format!(" mash {} every {e} s", buttons_text(b))).unwrap_or_default()),
            Cmd::Maybe(c, a, s) => format!("maybe {} {s} s", c.show(*a)),
            Cmd::Press(b, n) => format!("press {} x{n}", buttons_text(*b)),
            Cmd::Hold(b, s) => format!("hold {} {s} s", buttons_text(*b)),
            Cmd::Note(t) => format!("note: {t}"),
            other => format!("{other:?}"),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Route {
    pub name: String,
    pub cmds: Vec<Cmd>,
    /// Starts with `boot`: needs a fresh game.
    pub boot: bool,
}

const BUTTONS: [(&str, u16); 16] = [
    ("SELECT", btn::SELECT),
    ("L3", btn::L3),
    ("R3", btn::R3),
    ("START", btn::START),
    ("UP", btn::UP),
    ("RIGHT", btn::RIGHT),
    ("DOWN", btn::DOWN),
    ("LEFT", btn::LEFT),
    ("L2", btn::L2),
    ("R2", btn::R2),
    ("L1", btn::L1),
    ("R1", btn::R1),
    ("TRIANGLE", btn::TRIANGLE),
    ("CIRCLE", btn::CIRCLE),
    ("CROSS", btn::CROSS),
    ("SQUARE", btn::SQUARE),
];

fn parse_buttons(s: &str) -> Option<u16> {
    let mut b = 0;
    for p in s.split('+') {
        b |= BUTTONS.iter().find(|(n, _)| n.eq_ignore_ascii_case(p.trim()))?.1;
    }
    Some(b)
}

fn buttons_text(b: u16) -> String {
    BUTTONS.iter().filter(|(_, v)| b & v != 0).map(|(n, _)| *n).collect::<Vec<_>>().join("+")
}

/// Reads a script; errors name the line.
pub fn parse_script(text: &str) -> Result<Vec<Route>, String> {
    let mut routes: Vec<Route> = Vec::new();
    for (i, raw) in text.lines().enumerate() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let err = |what: &str| format!("line {}: {what}: {raw}", i + 1);
        let w: Vec<&str> = line.split_whitespace().collect();
        let num = |k: usize| w.get(k).and_then(|v| v.parse::<f64>().ok()).ok_or_else(|| err("number expected"));
        if w[0] == "route" {
            let name = w.get(1).ok_or_else(|| err("route needs a name"))?.to_string();
            routes.push(Route { name, cmds: Vec::new(), boot: false });
            continue;
        }
        let Some(route) = routes.last_mut() else {
            return Err(err("command before the first route"));
        };
        let cmd = match w[0] {
            "boot" => {
                if !route.cmds.is_empty() {
                    return Err(err("boot must come first in its route"));
                }
                route.boot = true;
                Cmd::Boot
            }
            "snap" => Cmd::Snap(PathBuf::from(line[4..].trim())),
            "set" => {
                let rest = line[3..].trim();
                let (k, v) = rest.split_once('=').ok_or_else(|| err("set TAB/ROW = VALUE"))?;
                Cmd::Set(k.trim().into(), v.trim().into())
            }
            "setup" => Cmd::Setup(line[5..].trim().into()),
            "restore" => Cmd::Restore,
            "wait" => Cmd::Wait(num(1)?),
            "watch" => Cmd::Watch(num(1)?),
            "sweep" => Cmd::Sweep(num(1)?),
            "perf" => Cmd::Perf(num(1)?, w.get(2).map_or_else(|| route.name.clone(), |s| s.to_string())),
            "capture" => Cmd::Capture(w.get(1).ok_or_else(|| err("capture NAME"))?.to_string()),
            "compare" => Cmd::Compare(w.get(1).ok_or_else(|| err("compare A B"))?.to_string(), w.get(2).ok_or_else(|| err("compare A B"))?.to_string()),
            "until" | "maybe" => {
                let (c, has_arg) = w.get(1).and_then(|c| Cond::parse(c)).ok_or_else(|| err("unknown condition"))?;
                let mut k = 2;
                let arg = if has_arg {
                    let a = w.get(2).ok_or_else(|| err("condition needs a value"))?;
                    k = 3;
                    let a = a.trim_start_matches("0x");
                    Some(if c == Cond::Area { u32::from_str_radix(a, 16) } else { a.parse() }.map_err(|_| err("bad value"))?)
                } else {
                    None
                };
                let secs = num(k)?;
                if w[0] == "maybe" {
                    Cmd::Maybe(c, arg, secs)
                } else {
                    let mash = if w.get(k + 1) == Some(&"mash") {
                        let b = w.get(k + 2).and_then(|b| parse_buttons(b)).ok_or_else(|| err("mash BUTTONS EVERY"))?;
                        Some((b, num(k + 3)?))
                    } else {
                        None
                    };
                    Cmd::Until(c, arg, mash, secs)
                }
            }
            "press" => Cmd::Press(w.get(1).and_then(|b| parse_buttons(b)).ok_or_else(|| err("unknown button"))?, w.get(2).and_then(|n| n.parse().ok()).unwrap_or(1)),
            "hold" => Cmd::Hold(w.get(1).and_then(|b| parse_buttons(b)).ok_or_else(|| err("unknown button"))?, num(2)?),
            "look" => Cmd::Look(num(1)? as f32, num(2)? as f32, num(3)?),
            "walk" => Cmd::Walk(num(1)? as f32, num(2)? as f32, num(3)?),
            "menu-first" => Cmd::MenuFirst,
            "menu-last" => Cmd::MenuLast,
            "title-line" => Cmd::TitleLine,
            "friend" => Cmd::Friend(w.get(1) == Some(&"online"), w.get(2).and_then(|m| m.parse().ok())),
            "alone" => Cmd::Alone,
            "maker" => Cmd::Maker(line[5..].trim().into()),
            "mode" => Cmd::Mode(line[4..].trim().into()),
            "cheat" => {
                let which = w.get(1).copied().filter(|x| matches!(*x, "god" | "onehit")).ok_or_else(|| err("cheat god|onehit on|off"))?;
                Cmd::Cheat(which.into(), w.get(2) == Some(&"on"))
            }
            "hunt" => Cmd::Hunt(w.get(1) == Some(&"on")),
            "fall" => Cmd::Fall(w.get(1) == Some(&"on")),
            "lose" => Cmd::Lose(num(1)? as u8, num(2)? as u8),
            "die" => Cmd::Die,
            "warp" => {
                let area = match w.get(1) {
                    Some(&"here") | None => None,
                    Some(a) => Some(u16::from_str_radix(a.trim_start_matches("0x"), 16).map_err(|_| err("warp AREA (hex)"))?),
                };
                Cmd::Warp(area, w.get(2).and_then(|d| d.parse().ok()).unwrap_or(0))
            }
            "expect-clear" => Cmd::ExpectClear,
            "note" => Cmd::Note(line[4..].trim().into()),
            other => return Err(err(&format!("unknown command {other}"))),
        };
        route.cmds.push(cmd);
    }
    if routes.is_empty() {
        return Err("no routes".into());
    }
    Ok(routes)
}

/// Routes left out by `--only` (listed in `OUT/skip.txt`).
pub fn route_skipped(out: &Path, r: usize) -> bool {
    std::fs::read_to_string(out.join("skip.txt")).is_ok_and(|t| t.lines().any(|l| l.trim().parse::<usize>().ok() == Some(r)))
}

pub struct Args {
    pub out: PathBuf,
    pub game: Option<PathBuf>,
    pub apis: Vec<String>,
    pub script: Option<PathBuf>,
    pub only: Vec<String>,
    pub validation: bool,
    pub resume: bool,
    pub windowed: bool,
    pub timeout: u64,
    pub max_restarts: u32,
    pub write_script: Option<PathBuf>,
}

pub fn parse(it: &mut dyn Iterator<Item = String>) -> Args {
    let mut a = Args { out: PathBuf::new(), game: None, apis: vec!["vulkan".into()], script: None, only: Vec::new(), validation: false, resume: false, windowed: false, timeout: 120, max_restarts: 30, write_script: None };
    let rest: Vec<String> = it.collect();
    let mut i = 0;
    while i < rest.len() {
        let v = rest.get(i + 1).cloned().unwrap_or_default();
        let flag = |a: &mut Args| match rest[i].as_str() {
            "--validation" => a.validation = true,
            "--resume" => a.resume = true,
            "--windowed" => a.windowed = true,
            _ => {}
        };
        match rest[i].as_str() {
            "--out" => a.out = PathBuf::from(&v),
            "--game" => a.game = Some(PathBuf::from(&v)),
            "--api" => {
                a.apis = match v.as_str() {
                    "both" => vec!["vulkan".into(), "dx12".into()],
                    x => x.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect(),
                }
            }
            "--script" => a.script = Some(PathBuf::from(&v)),
            "--only" => a.only = v.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect(),
            "--timeout" => a.timeout = v.parse().unwrap_or(a.timeout).max(30),
            "--write-script" => a.write_script = Some(PathBuf::from(&v)),
            "--validation" | "--resume" | "--windowed" => {
                flag(&mut a);
                i += 1;
                continue;
            }
            other => eprintln!("play test: ignoring {other}"),
        }
        i += 2;
    }
    a
}

/// One route's results, read back from `progress.txt`.
#[derive(Debug, Clone, Default)]
pub struct RouteResult {
    pub status: String,
    pub detail: String,
    pub checks: Vec<(String, String)>,
    pub perf: Vec<Vec<String>>,
    pub info: Vec<String>,
    pub begun: bool,
}

fn read_progress(path: &Path) -> (BTreeMap<usize, RouteResult>, Option<usize>) {
    let mut m: BTreeMap<usize, RouteResult> = BTreeMap::new();
    let mut open = None;
    if let Ok(f) = std::fs::File::open(path) {
        for l in std::io::BufReader::new(f).lines().map_while(Result::ok) {
            let f: Vec<&str> = l.split('\t').collect();
            let n = f.get(1).and_then(|n| n.parse::<usize>().ok());
            let Some(n) = n else { continue };
            let e = m.entry(n).or_default();
            match f[0] {
                "begin" => {
                    e.begun = true;
                    open = Some(n);
                }
                "end" => {
                    e.status = f.get(2).unwrap_or(&"").to_string();
                    e.detail = f.get(3).unwrap_or(&"").to_string();
                    if open == Some(n) {
                        open = None;
                    }
                }
                "check" => e.checks.push((f.get(2).unwrap_or(&"").to_string(), f.get(3).unwrap_or(&"").to_string())),
                "perf" => e.perf.push(f[2..].iter().map(|s| s.to_string()).collect()),
                "info" => e.info.push(f.get(2).unwrap_or(&"").to_string()),
                _ => {}
            }
        }
    }
    (m, open)
}

fn append(path: &Path, line: &str) {
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "{line}");
    }
}

/// The player's settings files copied into the test's config folder.
const CONFIG_FILES: [&str; 8] = ["display.ini", "extras.ini", "controls.ini", "controller.ini", "audio.ini", "saves.ini", "achievements.ini", "cheats.ini"];

pub fn run(a: Args) -> Result<bool, String> {
    let home = crate::display::game_folder();
    let text = match &a.script {
        Some(p) => std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))?,
        None => DEFAULT_SCRIPT.to_string(),
    };
    if let Some(p) = &a.write_script {
        std::fs::write(p, DEFAULT_SCRIPT).map_err(|e| format!("{}: {e}", p.display()))?;
        println!("play test: default script written to {}", p.display());
        return Ok(true);
    }
    let routes = parse_script(&text)?;
    let out = if a.out.as_os_str().is_empty() {
        let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        home.join("play-test-out").join(format!("run-{secs}"))
    } else {
        a.out.clone()
    };
    std::fs::create_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?;
    let out = std::fs::canonicalize(&out).unwrap_or(out);
    let game = match &a.game {
        Some(g) => std::fs::canonicalize(g).unwrap_or(g.clone()),
        None => crate::launcher::data_dir(),
    };
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let start = Instant::now();
    let mut all_ok = true;
    for api in &a.apis {
        let dir = out.join(api);
        let config = dir.join("config");
        let progress = dir.join("progress.txt");
        if !a.resume {
            let _ = std::fs::remove_file(&progress);
            let _ = std::fs::remove_file(dir.join("skip.txt"));
        }
        std::fs::create_dir_all(dir.join("shots")).map_err(|e| format!("{}: {e}", dir.display()))?;
        std::fs::create_dir_all(&config).map_err(|e| format!("{}: {e}", config.display()))?;
        // The player's own settings, copied (never linked); the API row
        // and windowed mode as asked.
        if !a.resume {
            for f in CONFIG_FILES {
                let src = home.join(f);
                if src.is_file() {
                    let _ = std::fs::copy(&src, config.join(f));
                }
            }
            if a.windowed {
                let ini = config.join("display.ini");
                let t = std::fs::read_to_string(&ini).unwrap_or_default();
                let mut lines: Vec<String> = t.lines().filter(|l| !l.trim_start().starts_with("mode")).map(str::to_string).collect();
                lines.push("mode = windowed".into());
                let _ = std::fs::write(&ini, lines.join("\n") + "\n");
            }
        }
        std::fs::write(dir.join("script.txt"), &text).map_err(|e| e.to_string())?;
        if !a.only.is_empty() {
            let skip: Vec<String> = routes.iter().enumerate().filter(|(_, r)| !a.only.iter().any(|o| r.name.contains(o.as_str()))).map(|(i, _)| i.to_string()).collect();
            let _ = std::fs::write(dir.join("skip.txt"), skip.join("\n"));
        }
        let wanted: Vec<usize> = (0..routes.len()).filter(|&r| !route_skipped(&dir, r)).collect();
        println!("play test ({api}): {} routes, results in {}", wanted.len(), dir.display());
        let mut restarts = 0;
        let mut run_n = 0;
        let mut last_exit = String::from("not started");
        loop {
            let (res, open) = read_progress(&progress);
            if let Some(b) = open {
                append(&progress, &format!("end\t{b}\tCRASH\tthe game stopped during this route ({last_exit}; run-{run_n:02}.log)"));
                continue;
            }
            let left: Vec<usize> = wanted.iter().copied().filter(|r| res.get(r).is_none_or(|x| x.status.is_empty())).collect();
            if left.is_empty() {
                break;
            }
            if restarts > a.max_restarts {
                println!("play test: stopped after {restarts} restarts");
                break;
            }
            run_n += 1;
            let log_path = dir.join(format!("run-{run_n:02}.log"));
            let log = std::fs::File::create(&log_path).map_err(|e| format!("{}: {e}", log_path.display()))?;
            let mut cmd = std::process::Command::new(&exe);
            cmd.arg("--play").arg(&game).current_dir(&config);
            // SOR_PLAY_TEST_SAVES=1: with a save folder of its own, for the
            // save screens between missions (without a card CROSS never leaves them).
            if std::env::var_os("SOR_PLAY_TEST_SAVES").is_some() {
                cmd.arg("--save-dir").arg(dir.join("saves"));
            } else {
                cmd.arg("--no-saves");
            }
            cmd.arg("--api").arg(api);
            if api == "dx12" {
                cmd.env("SOR_DX12", "1").env("SOR_DX12_FORCE", "1");
            }
            if a.validation {
                cmd.env("RHI_VK_VALIDATION", "1").env("RHI_DX12_VALIDATION", "1");
            }
            cmd.env("SOR_PLAY_TEST", &dir)
                .env("SOR_PLAY_TEST_HOME", &home)
                .env("SOR_PLAY_TEST_API", api)
                // The game's own mods, read in place (no link is ever made).
                .env("SOR_MODS_DIR", home.join("mods"))
                .env("SOR_HEADLESS", "1")
                .env("RUST_BACKTRACE", "1")
                .stdout(log.try_clone().map_err(|e| e.to_string())?)
                .stderr(log);
            println!("play test ({api}): starting the game (run {run_n}, {} routes left)", left.len());
            let mut child = cmd.spawn().map_err(|e| format!("{}: {e}", exe.display()))?;
            let alive = dir.join("alive.txt");
            let mut last_seen = std::fs::read(&alive).ok();
            let mut last_change = Instant::now();
            let status = loop {
                if let Some(s) = child.try_wait().map_err(|e| e.to_string())? {
                    break Some(s);
                }
                std::thread::sleep(Duration::from_millis(500));
                let now = std::fs::read(&alive).ok();
                if now != last_seen {
                    last_seen = now;
                    last_change = Instant::now();
                }
                if last_change.elapsed() > Duration::from_secs(a.timeout.max(60)) {
                    let _ = child.kill();
                    let _ = child.wait();
                    let what = String::from_utf8_lossy(last_seen.as_deref().unwrap_or(b"")).trim().to_string();
                    let (_, open) = read_progress(&progress);
                    let r = open.or(left.first().copied()).unwrap_or(0);
                    if open.is_none() {
                        append(&progress, &format!("begin\t{r}"));
                    }
                    append(&progress, &format!("end\t{r}\tHANG\tthe game stopped responding for {} s (last: {what}); run-{run_n:02}.log", a.timeout.max(60)));
                    break None;
                }
            };
            if let Some(s) = status {
                last_exit = exit_text(&s);
                let (res, open) = read_progress(&progress);
                let progressed = res.values().filter(|x| !x.status.is_empty()).count() > wanted.len() - left.len();
                if open.is_none() && !progressed && !s.success() {
                    let r = left[0];
                    append(&progress, &format!("begin\t{r}"));
                    append(&progress, &format!("end\t{r}\tCRASH\tthe game exited ({last_exit}) before this route; run-{run_n:02}.log"));
                } else if open.is_none() && !progressed {
                    // Quit without doing anything (a route it could not start).
                    let r = left[0];
                    append(&progress, &format!("begin\t{r}"));
                    append(&progress, &format!("end\t{r}\tFAIL\tthe game quit before this route ({last_exit}); run-{run_n:02}.log"));
                }
            }
            restarts += 1;
        }
        all_ok &= report_api(&dir, api, &routes)?;
    }
    write_index(&out, &a.apis, &routes, start.elapsed())?;
    Ok(all_ok)
}

/// How the game ended, in words.
fn exit_text(s: &std::process::ExitStatus) -> String {
    crate::settings_test::exit_text(s)
}

/// Error lines per route from the run logs.
fn log_errors(dir: &Path) -> BTreeMap<usize, Vec<String>> {
    let mut m: BTreeMap<usize, Vec<String>> = BTreeMap::new();
    let mut logs: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|d| d.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("run-") && n.to_string_lossy().ends_with(".log"))).collect())
        .unwrap_or_default();
    logs.sort();
    for p in logs {
        let Ok(text) = std::fs::read(&p) else { continue };
        let text = String::from_utf8_lossy(&text);
        let mut cur: Option<usize> = None;
        for l in text.lines() {
            if let Some(rest) = l.strip_prefix("play test: begin ") {
                cur = rest.split_whitespace().next().and_then(|n| n.parse().ok());
                continue;
            }
            if crate::settings_test::is_error_line(l) {
                if let Some(c) = cur {
                    let v = m.entry(c).or_default();
                    if v.len() < 4 {
                        v.push(l.chars().take(300).collect());
                    } else if v.len() == 4 {
                        v.push("...".into());
                    }
                }
            }
        }
    }
    m
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Final status of a route (log errors turn ok into ERRORS).
fn final_status(r: &RouteResult, errs: Option<&Vec<String>>) -> String {
    let mut st = if r.status.is_empty() { "NOT RUN".to_string() } else { r.status.clone() };
    if errs.is_some() && matches!(st.as_str(), "ok" | "note") {
        st = "ERRORS".into();
    }
    st
}

/// `summary.txt` for one API. True when nothing failed.
fn report_api(dir: &Path, api: &str, routes: &[Route]) -> Result<bool, String> {
    let (res, _) = read_progress(&dir.join("progress.txt"));
    let errs = log_errors(dir);
    let mut t = String::new();
    let mut bad = 0;
    let _ = writeln!(t, "Play test on {api}");
    for (i, r) in routes.iter().enumerate() {
        if route_skipped(dir, i) {
            continue;
        }
        let x = res.get(&i).cloned().unwrap_or_default();
        let st = final_status(&x, errs.get(&i));
        if !matches!(st.as_str(), "ok" | "note") {
            bad += 1;
        }
        let _ = writeln!(t, "\n{st:7} route {i} {}  -- {}", r.name, x.detail);
        for (k, d) in &x.checks {
            let _ = writeln!(t, "    {k}: {d}");
        }
        for p in &x.perf {
            let _ = writeln!(t, "    PERF {}", p.join("  "));
        }
        if let Some(e) = errs.get(&i) {
            for l in e {
                let _ = writeln!(t, "    LOG: {l}");
            }
        }
    }
    std::fs::write(dir.join("summary.txt"), &t).map_err(|e| e.to_string())?;
    println!("{t}");
    Ok(bad == 0)
}

/// `OUT/summary.txt` + `OUT/report.html`: every API, problems first, fps
/// table, every finding with its picture.
fn write_index(out: &Path, apis: &[String], routes: &[Route], took: Duration) -> Result<(), String> {
    let mut h = String::from("<!DOCTYPE html><html><head><meta charset=\"utf-8\"><title>Play test</title><style>body{font:14px system-ui,sans-serif;background:#16161a;color:#ddd;margin:20px;max-width:1400px}table{border-collapse:collapse;margin:8px 0}td,th{border-bottom:1px solid #333;padding:4px 8px;vertical-align:top;text-align:left}img{width:320px;display:block;margin:4px 0}.bad{color:#ff6b5b;font-weight:bold}.note{color:#e0b040}.ok{color:#7c7}h1,h2,h3{font-weight:600}.d{color:#999;font-size:12px}details{margin:4px 0}</style></head><body>");
    let _ = write!(h, "<h1>Play test</h1><p class=\"d\">Real game, {} API(s), took {:.0} min. Frames per second are from the real exe in these areas, with no picture read-backs during the timed windows.</p>", apis.len(), took.as_secs_f64() / 60.0);
    let mut summary = String::new();
    // Fps table across APIs.
    let _ = write!(h, "<h2>Frames per second</h2><table><tr><th>API, window size, display mode</th><th>Where</th><th>Area</th><th>fps</th><th>1% low</th><th>0.1% low</th><th>Both lows over 60</th><th>Game frames/s</th><th>Game 1% low</th><th>Game 0.1% low</th><th>GPU ms</th><th>Worst frame</th></tr>");
    for api in apis {
        let dir = out.join(api);
        let (res, _) = read_progress(&dir.join("progress.txt"));
        for x in res.values() {
            for p in &x.perf {
                let cell = |k: &str| p.iter().find(|s| s.starts_with(k)).map(|s| s[k.len()..].trim().to_string()).unwrap_or_default();
                let _ = write!(
                    h,
                    "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td class=\"{}\">{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                    esc(p.get(1).map_or(api.as_str(), |s| s.as_str())),
                    esc(p.first().map_or("", |s| s.as_str())),
                    esc(&cell("area")),
                    esc(&cell("fps")),
                    esc(&cell("1% low")),
                    esc(&cell("0.1% low")),
                    if cell("pass") == "yes" { "ok" } else { "bad" },
                    esc(&cell("pass")),
                    esc(&cell("game frames/s")),
                    esc(&cell("game 1% low")),
                    esc(&cell("game 0.1% low")),
                    esc(&cell("GPU ms")),
                    esc(&cell("worst frame"))
                );
            }
        }
    }
    h.push_str("</table>");
    for api in apis {
        let dir = out.join(api);
        let (res, _) = read_progress(&dir.join("progress.txt"));
        let errs = log_errors(&dir);
        let _ = write!(h, "<h2>{}</h2>", esc(api));
        if let Ok(s) = std::fs::read_to_string(dir.join("summary.txt")) {
            summary.push_str(&s);
            summary.push('\n');
        }
        for (i, r) in routes.iter().enumerate() {
            if route_skipped(&dir, i) {
                continue;
            }
            let x = res.get(&i).cloned().unwrap_or_default();
            let st = final_status(&x, errs.get(&i));
            let class = match st.as_str() {
                "ok" => "ok",
                "note" => "note",
                _ => "bad",
            };
            let _ = write!(h, "<h3><span class=\"{class}\">{}</span> {} <span class=\"d\">{}</span></h3>", esc(&st), esc(&r.name), esc(&x.detail));
            for (k, d) in &x.checks {
                let kc = if k.starts_with("note ") { "note" } else { "bad" };
                let _ = write!(h, "<div><span class=\"{kc}\">{}</span> {}", esc(k), esc(d));
                // Pictures named in the detail: [name.png] and "...: name.png".
                for w in d.split(|c: char| c == '[' || c == ']' || c == ' ' || c == ',' || c == ';' || c == ')') {
                    if w.ends_with(".png") && dir.join("shots").join(w).exists() {
                        let _ = write!(h, "<a href=\"{api}/shots/{w}\"><img src=\"{api}/shots/{w}\" loading=\"lazy\"></a>");
                    }
                }
                h.push_str("</div>");
            }
            if let Some(e) = errs.get(&i) {
                let _ = write!(h, "<div class=\"bad\">log errors</div><div class=\"d\">{}</div>", esc(&e.join("\n")));
            }
            let _ = write!(h, "<details><summary class=\"d\">steps</summary><div class=\"d\">{}</div></details>", x.info.iter().map(|s| esc(s)).collect::<Vec<_>>().join("<br>"));
        }
    }
    h.push_str("</body></html>");
    std::fs::write(out.join("report.html"), h).map_err(|e| e.to_string())?;
    std::fs::write(out.join("summary.txt"), summary).map_err(|e| e.to_string())?;
    println!("play test: report in {}", out.join("report.html").display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The default script reads, and every row it sets is an F1 row.
    #[test]
    fn default_script_parses() {
        let routes = parse_script(DEFAULT_SCRIPT).expect("script");
        assert!(routes.len() >= 6);
        let rows = crate::settings_menu::test_rows();
        for r in &routes {
            for c in &r.cmds {
                if let Cmd::Set(k, _) = c {
                    assert!(rows.iter().any(|x| &x.key == k), "no row {k}");
                }
            }
        }
    }

    #[test]
    fn script_errors_name_the_line() {
        let e = parse_script("route a\n  bogus 1\n").unwrap_err();
        assert!(e.contains("line 2"), "{e}");
        let r = parse_script("route a\n boot\n until area 0x71 30 mash CROSS+UP 0.5\n press START 2\n").unwrap();
        assert_eq!(r[0].cmds[1], Cmd::Until(Cond::Area, Some(0x71), Some((btn::CROSS | btn::UP, 0.5)), 30.0));
        assert!(r[0].boot);
    }
}
