//! The launcher window: shown when the game is started with no arguments.
//!
//! One small window with the game's main settings (written to `display.ini`),
//! the first-time install from the player's own disc image, the optional
//! extras that run on the player's PC (enhanced textures, HD movies, 16:9
//! menu art, texture and model export) and a Play button.
//!
//! Every long job runs as this same exe with its command-line flag
//! (`--install`, `--enhance`, `--wide-art`, `--extract`, `--verify-data`) in
//! its own console window, so its progress stays visible and the launcher
//! stays responsive. Play starts the game as a new process (`--play`) and
//! closes the launcher: winit allows only one event loop per process.
//!
//! Drawing uses the menus' software canvas (`ui::Canvas`) shown through
//! `softbuffer`, so the launcher needs no GPU and opens on any PC.

use std::num::NonZeroU32;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Window, WindowId};

use crate::ui::{rgb, Canvas, Face, Fonts, Rgba};

const W: f32 = 1000.0;
const H: f32 = 660.0;
const VERSION: &str = env!("CARGO_PKG_VERSION");

const BG_TOP: Rgba = rgb(0x1a140e, 1.0);
const BG_BOTTOM: Rgba = rgb(0x0a0806, 1.0);
const GOLD: Rgba = rgb(0xd4ad62, 1.0);
const GOLD_DIM: Rgba = rgb(0x8a7040, 1.0);
const TEXT: Rgba = rgb(0xe8dcc4, 1.0);
const MUTED: Rgba = rgb(0x9a8c74, 1.0);
const PANEL: Rgba = rgb(0xffffff, 0.04);
const HOVER: Rgba = rgb(0xd4ad62, 0.12);
const GOOD: Rgba = rgb(0x8fc27a, 1.0);
const WARN: Rgba = rgb(0xe0a050, 1.0);

/// `launcher.ini` beside the game: whether the launcher shows at start.
fn launcher_ini(folder: &Path) -> PathBuf {
    folder.join("launcher.ini")
}

/// Whether the launcher should show at start (`launcher.ini`: show = on|off).
pub fn wanted(folder: &Path) -> bool {
    let Ok(text) = std::fs::read_to_string(launcher_ini(folder)) else { return true };
    !text.lines().any(|l| {
        let l = l.trim();
        l.split_once('=').is_some_and(|(k, v)| k.trim() == "show" && v.trim().eq_ignore_ascii_case("off"))
    })
}

fn set_wanted(folder: &Path, on: bool) {
    let text = format!(
        "# Shadow of Rome: Reforged launcher\n# show: on (the launcher opens first) or off (straight into the game;\n# start the exe with --launcher to see it again)\nshow = {}\n",
        if on { "on" } else { "off" }
    );
    let _ = std::fs::write(launcher_ini(folder), text);
}

/// One setting row: a `display.ini` key and the values it cycles through.
struct Setting {
    key: &'static str,
    label: &'static str,
    /// (value in display.ini, what the row shows)
    values: Vec<(String, String)>,
    cur: usize,
}

fn setting(key: &'static str, label: &'static str, values: &[(&str, &str)]) -> Setting {
    Setting {
        key,
        label,
        values: values.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect(),
        cur: 0,
    }
}

fn settings() -> Vec<Setting> {
    let mut aa = vec![("off", "Off"), ("taa", "TAA"), ("fsr", "AMD FSR 4 / 3.1"), ("xess", "Intel XeSS"), ("fsr1", "FSR 1 (built-in)")];
    if cfg!(feature = "dlss") {
        aa.push(("dlss", "DLSS (NVIDIA RTX)"));
    }
    vec![
        setting("mode", "Display mode", &[("borderless", "Borderless"), ("fullscreen", "Fullscreen"), ("windowed", "Windowed")]),
        setting("aspect", "Picture shape", &[("auto", "Match screen"), ("16:9", "16:9"), ("16:10", "16:10"), ("21:9", "21:9"), ("32:9", "32:9")]),
        setting("graphics_api", "Graphics API", &[("auto", "Automatic"), ("vulkan", "Vulkan"), ("dx12", if crate::startup::DX12_READY { "DirectX 12" } else { "DirectX 12 (not ready: runs Vulkan)" })]),
        setting("renderer", "Renderer", &[("native", "Native PC renderer"), ("ps2", "PS2 graphics translation")]),
        setting("anti_aliasing", "Anti-aliasing", &aa),
        setting("upscaling", "Upscaling (DLSS/FSR/XeSS)", &[("native", "Native"), ("quality", "Quality"), ("balanced", "Balanced"), ("performance", "Performance"), ("ultra", "Ultra performance")]),
        setting("ray_tracing", "Ray tracing", &[("off", "Off"), ("shadows", "Shadows"), ("medium", "Medium"), ("high", "High"), ("ultra", "Ultra")]),
        setting("fps_cap", "Frame rate cap", &[("60", "60"), ("120", "120"), ("144", "144"), ("165", "165"), ("240", "240"), ("1000", "1000"), ("0", "No cap")]),
        setting("vsync", "VSync", &[("off", "Off"), ("on", "On"), ("fast", "Fast")]),
        setting("movies", "Movies", &[("hd", "HD (when upscaled)"), ("original", "Original")]),
        setting("pictures", "Menu pictures", &[("16:9", "16:9 (when generated)"), ("original", "Original + side fill")]),
        setting("language", "Language", &[("english", "English"), ("french", "Français"), ("german", "Deutsch"), ("spanish", "Español"), ("italian", "Italiano")]),
    ]
}

/// Reads `key = value` pairs from an ini file (comments skipped).
fn read_ini(path: &Path) -> Vec<(String, String)> {
    let text = std::fs::read_to_string(path).unwrap_or_default();
    text.lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .filter_map(|l| l.split_once('='))
        .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
        .collect()
}

/// Sets `key = value` in ini text, keeping every other line and comment;
/// appends the key if it is not there.
fn set_ini_value(text: &str, key: &str, value: &str) -> String {
    let mut out = String::with_capacity(text.len() + 32);
    let mut found = false;
    for line in text.lines() {
        let t = line.trim_start();
        let is_key = !t.starts_with('#') && t.split_once('=').is_some_and(|(k, _)| k.trim() == key);
        if is_key && !found {
            out.push_str(&format!("{key} = {value}\n"));
            found = true;
        } else if !is_key {
            out.push_str(line);
            out.push('\n');
        }
    }
    if !found {
        out.push_str(&format!("{key} = {value}\n"));
    }
    out
}

/// The optional jobs, each run as this exe with a flag in its own window.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Job {
    Install,
    Verify,
    Textures,
    Movies,
    WideArt,
    Export,
}

impl Job {
    fn name(self) -> &'static str {
        match self {
            Job::Install => "Install from disc image",
            Job::Verify => "Check game files",
            Job::Textures => "Generate enhanced textures",
            Job::Movies => "Upscale movies",
            Job::WideArt => "Generate 16:9 menu art",
            Job::Export => "Export textures and models",
        }
    }
    fn blurb(self) -> &'static str {
        match self {
            Job::Install | Job::Verify => "",
            Job::Textures => "AI-upscales every texture 4x and adds PBR maps (Real-ESRGAN).",
            Job::Movies => "AI-upscales the 70 movies to HD: hours on a fast GPU, ~5 GB.",
            Job::WideArt => "Widens the 4:3 menu pictures with AI (NVIDIA GPU + Python).",
            Job::Export => "Every texture as PNG and every model as glTF, for modding.",
        }
    }
    /// Its tools are Windows programs set up with PowerShell or Python.
    fn windows_only(self) -> bool {
        matches!(self, Job::Textures | Job::Movies | Job::WideArt)
    }
    fn args(self, iso: Option<&Path>) -> Vec<String> {
        let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        match self {
            Job::Install => {
                let mut v = s(&["--install"]);
                v.push(iso.map(|p| p.display().to_string()).unwrap_or_default());
                v
            }
            Job::Verify => s(&["--verify-data"]),
            Job::Textures => s(&["--enhance", "textures"]),
            Job::Movies => s(&["--enhance", "movies"]),
            Job::WideArt => s(&["--wide-art"]),
            Job::Export => s(&["--extract", "all"]),
        }
    }
}

/// What is installed and which extras have been made.
#[derive(Clone)]
struct Status {
    installed: Result<(), String>,
    textures: bool,
    movies: bool,
    wide_art: bool,
    export: bool,
}

/// True if `dir` exists and holds anything.
fn nonempty(dir: &Path) -> bool {
    std::fs::read_dir(dir).is_ok_and(|mut r| r.next().is_some())
}

fn scan(folder: &Path) -> Status {
    let game = folder.join("game");
    let mods = folder.join("mods");
    Status {
        installed: sor_install::installed(&game).map(|_| ()),
        textures: nonempty(&mods.join(sor_enhance::TEXTURE_MOD).join("textures")),
        movies: game.join("movies-hd").join("index.txt").is_file(),
        wide_art: nonempty(&mods.join(crate::launcher::WIDE_ART_MOD).join("wide-art")),
        export: folder.join("extracted").join("README.txt").is_file(),
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Hit {
    Setting(usize),
    Job(Job),
    ShowAtStart,
    Play,
    Quit,
}

struct Model {
    folder: PathBuf,
    settings: Vec<Setting>,
    status: Status,
    show_at_start: bool,
    running: Option<(Job, Child)>,
    message: String,
    /// The last line a running job wrote, when its output comes here.
    output: Option<Arc<Mutex<String>>>,
    /// A controller drives the launcher: show its buttons in the help line.
    pad: bool,
    wine: bool,
    hover: Option<Hit>,
    hits: Vec<([f32; 4], Hit)>,
}

impl Model {
    fn new(folder: PathBuf) -> Model {
        let mut settings = settings();
        let ini = read_ini(&folder.join("display.ini"));
        for s in &mut settings {
            if let Some((_, v)) = ini.iter().find(|(k, _)| k == s.key) {
                match s.values.iter().position(|(a, _)| a.eq_ignore_ascii_case(v)) {
                    Some(i) => s.cur = i,
                    None => {
                        // A value set by hand or in game: keep it in the cycle.
                        s.values.insert(0, (v.clone(), v.clone()));
                        s.cur = 0;
                    }
                }
            } else if let Some(i) = default_index(s) {
                s.cur = i;
            }
        }
        let status = scan(&folder);
        let show_at_start = wanted(&folder);
        Model { folder, settings, status, show_at_start, running: None, message: String::new(), output: None, pad: false, wine: crate::proton::wine(), hover: None, hits: Vec::new() }
    }

    fn installed(&self) -> bool {
        self.status.installed.is_ok()
    }

    /// Cycles a setting and writes it to display.ini at once.
    fn cycle(&mut self, i: usize, back: bool) {
        let s = &mut self.settings[i];
        let n = s.values.len();
        s.cur = if back { (s.cur + n - 1) % n } else { (s.cur + 1) % n };
        let path = self.folder.join("display.ini");
        let text = std::fs::read_to_string(&path).unwrap_or_else(|_| "# Shadow of Rome: Reforged display settings\n".into());
        let text = set_ini_value(&text, s.key, &s.values[s.cur].0);
        if let Err(e) = std::fs::write(&path, text) {
            self.message = format!("Could not save display.ini: {e}");
        }
    }

    fn start(&mut self, job: Job) {
        if self.running.is_some() {
            return;
        }
        if self.wine && job.windows_only() {
            self.message = crate::launcher::WINDOWS_ONLY.into();
            return;
        }
        let iso = if job == Job::Install {
            // The file window wants a mouse: look in the usual places first
            // where there may be none (Steam Deck).
            let found = if self.wine || self.pad { crate::proton::find_iso(&self.folder) } else { None };
            match found.or_else(|| if self.pad { None } else { pick_iso() }) {
                Some(p) => Some(p),
                None => {
                    self.message = "No disc image chosen. Put your .iso beside the game or in Downloads, then Install (or click it to choose a file).".into();
                    return;
                }
            }
        } else {
            None
        };
        if job != Job::Install && !self.installed() {
            self.message = "Install the game from your disc image first.".into();
            return;
        }
        self.output = None;
        let spawned = if self.wine {
            spawn_piped(&self.folder, &job.args(iso.as_deref())).map(|(c, out)| {
                self.output = Some(out);
                c
            })
        } else {
            spawn_job(&self.folder, &job.args(iso.as_deref()))
        };
        match spawned {
            Ok(child) => {
                self.message = if self.wine {
                    format!("{}: starting", job.name())
                } else {
                    format!("{}: running in its own window. Close that window to stop it.", job.name())
                };
                self.running = Some((job, child));
            }
            Err(e) => self.message = format!("Could not start {}: {e}", job.name()),
        }
    }

    /// Checks on a running job; true when something changed.
    fn poll(&mut self) -> bool {
        let Some((job, child)) = &mut self.running else { return false };
        match child.try_wait() {
            Ok(None) => {
                let Some(line) = self.output.as_ref().map(|o| o.lock().unwrap().clone()) else { return false };
                let new = !line.is_empty() && line != self.message;
                if new {
                    self.message = line;
                }
                new
            }
            Ok(Some(st)) => {
                self.message = if st.success() {
                    format!("{}: done.", job.name())
                } else if let Some(o) = &self.output {
                    // Its last line says why.
                    o.lock().unwrap().trim_start_matches("reforged: ").to_string()
                } else {
                    format!("{}: stopped (see its window).", job.name())
                };
                self.running = None;
                self.status = scan(&self.folder);
                true
            }
            Err(e) => {
                self.message = format!("{}: {e}", job.name());
                self.running = None;
                true
            }
        }
    }

    fn hit(&self, x: f32, y: f32) -> Option<Hit> {
        self.hits.iter().find(|(r, _)| x >= r[0] && y >= r[1] && x < r[0] + r[2] && y < r[1] + r[3]).map(|(_, h)| *h)
    }

    /// Moves the highlight one step with the d-pad: to the nearest thing
    /// straight in that direction.
    fn step(&mut self, dx: f32, dy: f32) {
        let Some(from) = self.hover.and_then(|h| self.hits.iter().find(|x| x.1 == h)).map(|x| x.0) else {
            self.hover = [Hit::Play, Hit::Job(Job::Install)].into_iter().find(|h| self.hits.iter().any(|x| x.1 == *h)).or(self.hits.first().map(|x| x.1));
            return;
        };
        let mid = |r: &[f32; 4]| (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
        let (fx, fy) = mid(&from);
        let best = self
            .hits
            .iter()
            .filter_map(|(r, h)| {
                let (x, y) = mid(r);
                let along = (x - fx) * dx + (y - fy) * dy;
                let share = |a: f32, al: f32, b: f32, bl: f32| b < a + al && a < b + bl;
                let line = if dy != 0.0 { share(from[0], from[2], r[0], r[2]) } else { share(from[1], from[3], r[1], r[3]) };
                (along > 1.0 && line).then_some((along, *h))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, h)) = best {
            self.hover = Some(h);
        }
    }

    /// Draws the whole window at `scale` (physical pixels per logical).
    fn draw(&mut self, fonts: &Fonts, scale: f32) -> Canvas {
        let s = scale;
        let mut c = Canvas::new((W * s) as u32, (H * s) as u32);
        c.rect_with(0.0, 0.0, W * s, H * s, |_, y| {
            let t = y / (H * s);
            [0, 1, 2, 3].map(|i| BG_TOP[i] + (BG_BOTTOM[i] - BG_TOP[i]) * t)
        });
        self.hits.clear();
        let hover = self.hover;
        let mut hits = Vec::new();
        let mut button = |c: &mut Canvas, r: [f32; 4], hit: Hit, enabled: bool| {
            if enabled {
                hits.push((r, hit));
            }
            let fill = if enabled && hover == Some(hit) { HOVER } else { PANEL };
            c.rrect(r[0] * s, r[1] * s, r[2] * s, r[3] * s, 6.0 * s, fill);
            c.rrect_line(r[0] * s, r[1] * s, r[2] * s, r[3] * s, 6.0 * s, 1.0 * s, if enabled { GOLD_DIM } else { rgb(0x403528, 1.0) });
        };
        let text = |c: &mut Canvas, face: Face, size: f32, x: f32, y: f32, t: &str, col: Rgba| {
            c.text(fonts, face, size * s, x * s, y * s, t, col);
        };

        // Header.
        text(&mut c, Face::Cinzel, 38.0, 40.0, 62.0, "SHADOW OF ROME", GOLD);
        text(&mut c, Face::Belleza, 18.0, 42.0, 88.0, &format!("Reforged  ·  PC recompilation  ·  v{VERSION}"), MUTED);
        if cfg!(feature = "dlss") {
            // NVIDIA's DLSS licence asks for attribution on the splash/about screen.
            c.text_right(fonts, Face::Belleza, 14.0 * s, (W - 40.0) * s, 88.0 * s, "Uses NVIDIA DLSS technology", MUTED);
        }
        c.rect(40.0 * s, 104.0 * s, (W - 80.0) * s, 1.0 * s, GOLD_DIM);

        // Settings column.
        text(&mut c, Face::Cinzel, 20.0, 40.0, 140.0, "SETTINGS", GOLD);
        let (x0, w0, rh) = (40.0, 500.0, 31.0);
        let mut y = 152.0;
        for (i, st) in self.settings.iter().enumerate() {
            let r = [x0, y, w0, rh - 4.0];
            self.hits.push(button_hits(&mut c, r, Hit::Setting(i), hover, s));
            text(&mut c, Face::Belleza, 17.0, x0 + 14.0, y + 19.0, st.label, TEXT);
            let v = &st.values[st.cur].1;
            let vw = Canvas::measure(fonts, Face::Belleza, 17.0 * s, v) / s;
            let rx = x0 + w0 - 14.0;
            c.triangle(((rx - vw - 22.0) * s, (y + 13.5) * s), ((rx - vw - 15.0) * s, (y + 9.0) * s), ((rx - vw - 15.0) * s, (y + 18.0) * s), GOLD_DIM);
            text(&mut c, Face::Belleza, 17.0, rx - vw - 8.0, y + 19.0, v, GOLD);
            c.triangle(((rx + 7.0) * s, (y + 13.5) * s), (rx * s, (y + 9.0) * s), (rx * s, (y + 18.0) * s), GOLD_DIM);
            y += rh;
        }
        let help = if self.pad {
            "Left / right: change. A: press. Menu: play. B: quit. Saved to display.ini."
        } else {
            "Click: next value. Right-click: previous. Saved to display.ini."
        };
        text(&mut c, Face::Belleza, 14.0, x0, y + 14.0, help, MUTED);
        text(&mut c, Face::Belleza, 14.0, x0, y + 32.0, "Everything else (HUD, effects, controls, mods) is in game: press F1, or pause > Options.", MUTED);

        // Right column: game data.
        let (x1, w1) = (580.0, 380.0);
        text(&mut c, Face::Cinzel, 20.0, x1, 140.0, "GAME", GOLD);
        let (line, col) = match &self.status.installed {
            Ok(()) => ("Installed from your disc. The ISO is no longer needed.".to_string(), GOOD),
            Err(_) => ("Not installed. You need your own PAL disc image (SLES-52950).".to_string(), WARN),
        };
        text(&mut c, Face::Belleza, 15.0, x1, 166.0, &line, col);
        let busy = self.running.is_some();
        let job = if self.installed() { Job::Verify } else { Job::Install };
        let r = [x1, 178.0, w1, 34.0];
        button(&mut c, r, Hit::Job(job), !busy);
        text(&mut c, Face::Belleza, 17.0, x1 + 14.0, 201.0, &format!("{}{}", job.name(), if job == Job::Install { "…" } else { "" }), if busy { MUTED } else { TEXT });

        // Extras.
        text(&mut c, Face::Cinzel, 20.0, x1, 250.0, "OPTIONAL EXTRAS", GOLD);
        let mut y = 262.0;
        let extras = [
            (Job::Textures, self.status.textures),
            (Job::Movies, self.status.movies),
            (Job::WideArt, self.status.wide_art),
            (Job::Export, self.status.export),
        ];
        for (job, done) in extras {
            let here = !(self.wine && job.windows_only());
            let enabled = !busy && self.installed() && here;
            let r = [x1, y, w1, 54.0];
            button(&mut c, r, Hit::Job(job), enabled);
            text(&mut c, Face::Belleza, 17.0, x1 + 14.0, y + 22.0, job.name(), if enabled { TEXT } else { MUTED });
            let (tag, tc) = if self.running.as_ref().is_some_and(|(j, _)| *j == job) {
                ("running", WARN)
            } else if done {
                ("done", GOOD)
            } else {
                ("not run", MUTED)
            };
            c.text_right(fonts, Face::Belleza, 14.0 * s, (x1 + w1 - 12.0) * s, (y + 21.0) * s, tag, tc);
            text(&mut c, Face::Belleza, 13.0, x1 + 14.0, y + 42.0, if here { job.blurb() } else { crate::launcher::WINDOWS_ONLY }, MUTED);
            y += 62.0;
        }
        if !self.status.wide_art {
            text(&mut c, Face::Belleza, 13.0, x1, y + 4.0, "Without 16:9 menu art, menus fill the sides with a soft edge blend.", MUTED);
        }

        // Message line, show-at-start box, Play and Quit.
        if !self.message.is_empty() {
            text(&mut c, Face::Belleza, 14.0, 40.0, H - 70.0, &self.message, WARN);
        }
        let r = [40.0, H - 52.0, 18.0, 18.0];
        button(&mut c, r, Hit::ShowAtStart, true);
        if self.show_at_start {
            c.rect((r[0] + 4.0) * s, (r[1] + 4.0) * s, 10.0 * s, 10.0 * s, GOLD);
        }
        text(&mut c, Face::Belleza, 15.0, 66.0, H - 38.0, "Show this launcher at start (start the exe with --launcher to get it back)", MUTED);

        let r = [x1 + w1 - 230.0, H - 66.0, 230.0, 46.0];
        let can_play = self.installed() && !busy;
        if can_play {
            self.hits.push((r, Hit::Play));
            let fill = if hover == Some(Hit::Play) { rgb(0xe8c47a, 1.0) } else { GOLD };
            c.rrect(r[0] * s, r[1] * s, r[2] * s, r[3] * s, 8.0 * s, fill);
        } else {
            c.rrect(r[0] * s, r[1] * s, r[2] * s, r[3] * s, 8.0 * s, rgb(0x3a3024, 1.0));
        }
        c.text_centred(fonts, Face::Cinzel, 24.0 * s, (r[0] + r[2] / 2.0) * s, (r[1] + 31.0) * s, "PLAY", rgb(0x1a140e, 1.0));
        let r = [x1 + w1 - 340.0, H - 66.0, 96.0, 46.0];
        button(&mut c, r, Hit::Quit, true);
        c.text_centred(fonts, Face::Belleza, 17.0 * s, (r[0] + r[2] / 2.0) * s, (r[1] + 29.0) * s, "Quit", TEXT);

        self.hits.extend(hits);
        c
    }
}

/// Draws a setting row's panel and returns its hit area.
fn button_hits(c: &mut Canvas, r: [f32; 4], hit: Hit, hover: Option<Hit>, s: f32) -> ([f32; 4], Hit) {
    let fill = if hover == Some(hit) { HOVER } else { PANEL };
    c.rrect(r[0] * s, r[1] * s, r[2] * s, r[3] * s, 5.0 * s, fill);
    (r, hit)
}

/// The value a fresh display.ini would have (the game's defaults).
fn default_index(s: &Setting) -> Option<usize> {
    let d = match s.key {
        "mode" => "borderless",
        "aspect" => "auto",
        "graphics_api" => "auto",
        "renderer" => "native",
        "anti_aliasing" => "off",
        "upscaling" => "quality",
        "ray_tracing" => "off",
        "fps_cap" => "1000",
        "vsync" => if crate::proton::steam_deck() { "on" } else { "off" },
        "movies" => "hd",
        "pictures" => "16:9",
        "language" => "english",
        _ => return None,
    };
    s.values.iter().position(|(a, _)| a == d)
}

#[cfg(windows)]
fn pick_iso() -> Option<PathBuf> {
    rfd::FileDialog::new()
        .set_title("Choose your Shadow of Rome disc image (PAL, SLES-52950)")
        .add_filter("Disc image (*.iso)", &["iso", "ISO"])
        .add_filter("All files", &["*"])
        .pick_file()
}

#[cfg(not(windows))]
fn pick_iso() -> Option<PathBuf> {
    None
}

/// Runs this exe with `args` in its own console window that stays open
/// at the end until a key is pressed.
#[cfg(windows)]
fn spawn_job(folder: &Path, args: &[String]) -> std::io::Result<Child> {
    use std::os::windows::process::CommandExt;
    const CREATE_NEW_CONSOLE: u32 = 0x10;
    let exe = std::env::current_exe()?;
    let mut line = format!("/s /c \"\"{}\"", exe.display());
    for a in args {
        line.push_str(&format!(" \"{a}\""));
    }
    line.push_str(" & echo. & pause\"");
    Command::new("cmd").raw_arg(line).current_dir(folder).creation_flags(CREATE_NEW_CONSOLE).spawn()
}

#[cfg(not(windows))]
fn spawn_job(folder: &Path, args: &[String]) -> std::io::Result<Child> {
    Command::new(std::env::current_exe()?).args(args).current_dir(folder).spawn()
}

/// Runs this exe with `args` without a window of its own and keeps the last
/// line it wrote (Wine and Proton: there a console window needs a keyboard).
fn spawn_piped(folder: &Path, args: &[String]) -> std::io::Result<(Child, Arc<Mutex<String>>)> {
    use std::process::Stdio;
    let mut child = Command::new(std::env::current_exe()?)
        .args(args)
        .current_dir(folder)
        .env(crate::launcher::NO_DIALOGS, "1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let last = Arc::new(Mutex::new(String::new()));
    if let Some(o) = child.stdout.take() {
        keep_last_line(o, last.clone());
    }
    if let Some(e) = child.stderr.take() {
        keep_last_line(e, last.clone());
    }
    Ok((child, last))
}

/// Reads `from` to its end on a thread of its own; `last` holds the newest
/// line (progress lines rewrite themselves with a carriage return).
fn keep_last_line(mut from: impl std::io::Read + Send + 'static, last: Arc<Mutex<String>>) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        let (mut line, mut buf) = (Vec::new(), [0u8; 512]);
        while let Ok(n) = from.read(&mut buf) {
            if n == 0 {
                break;
            }
            line.extend_from_slice(&buf[..n]);
            let text = String::from_utf8_lossy(&line).into_owned();
            if let Some(t) = text.split(['\r', '\n']).map(str::trim).filter(|t| !t.is_empty()).last() {
                *last.lock().unwrap() = t.to_string();
            }
            if let Some(i) = line.iter().rposition(|&b| b == b'\r' || b == b'\n') {
                line.drain(..=i);
            }
        }
    })
}

/// Starts the game as its own process.
fn spawn_game(folder: &Path) -> std::io::Result<Child> {
    Command::new(std::env::current_exe()?)
        .arg("--play")
        .arg(folder.join("game"))
        .current_dir(folder)
        .spawn()
}

struct App {
    model: Model,
    fonts: Fonts,
    window: Option<Rc<Window>>,
    surface: Option<softbuffer::Surface<Rc<Window>, Rc<Window>>>,
    cursor: (f32, f32),
    dirty: bool,
    pads: Pads,
    focused: bool,
    /// The game, once Play started it.
    game: Option<Child>,
    result: Result<(), String>,
}

/// Controllers in the launcher.
struct Pads {
    pads: crate::gamepad::Gamepads,
    was: crate::gamepad::MenuPad,
    /// When a held direction repeats next.
    again: Instant,
}

/// How often the controllers are read.
const PAD_POLL: Duration = Duration::from_millis(16);

impl Pads {
    /// What was pressed since the last look (a held direction repeats).
    fn read(&mut self) -> crate::gamepad::MenuPad {
        self.pads.poll();
        let now = self.pads.menu_pad().unwrap_or_default();
        let was = std::mem::replace(&mut self.was, now);
        let t = Instant::now();
        let any = |m: &crate::gamepad::MenuPad| m.up || m.down || m.left || m.right;
        let repeat = any(&now) && any(&was) && t >= self.again;
        if any(&now) && !any(&was) {
            self.again = t + Duration::from_millis(400);
        } else if repeat {
            self.again = t + Duration::from_millis(110);
        }
        crate::gamepad::MenuPad {
            up: now.up && (!was.up || repeat),
            down: now.down && (!was.down || repeat),
            left: now.left && (!was.left || repeat),
            right: now.right && (!was.right || repeat),
            confirm: now.confirm && !was.confirm,
            back: now.back && !was.back,
            close: now.close && !was.close,
            ..Default::default()
        }
    }
}

impl App {
    fn redraw(&mut self) {
        let (Some(window), Some(surface)) = (&self.window, &mut self.surface) else { return };
        let size = window.inner_size();
        let (Some(w), Some(h)) = (NonZeroU32::new(size.width), NonZeroU32::new(size.height)) else { return };
        if surface.resize(w, h).is_err() {
            return;
        }
        let (scale, ox, oy) = fit(size);
        let canvas = self.model.draw(&self.fonts, scale);
        let bytes = canvas.bytes();
        let Ok(mut buf) = surface.buffer_mut() else { return };
        let cw = canvas.w as usize;
        for y in 0..size.height as usize {
            for x in 0..size.width as usize {
                let (cx, cy) = (x.wrapping_sub(ox as usize), y.wrapping_sub(oy as usize));
                let v = if cx < cw && cy < canvas.h as usize {
                    let i = (cy * cw + cx) * 4;
                    (bytes[i] as u32) << 16 | (bytes[i + 1] as u32) << 8 | bytes[i + 2] as u32
                } else {
                    0
                };
                buf[y * size.width as usize + x] = v;
            }
        }
        let _ = buf.present();
        self.dirty = false;
    }

    fn under_mouse(&self) -> Option<Hit> {
        let (s, ox, oy) = self.window.as_ref().map_or((1.0, 0.0, 0.0), |w| fit(w.inner_size()));
        self.model.hit((self.cursor.0 - ox) / s, (self.cursor.1 - oy) / s)
    }

    fn click(&mut self, el: &ActiveEventLoop, back: bool) {
        self.model.pad = false;
        self.dirty = true;
        let Some(hit) = self.under_mouse() else { return };
        self.press(el, hit, back);
    }

    /// One look at the controllers: the d-pad or left stick moves the
    /// highlight and changes settings, A presses, Menu plays, B quits.
    fn controller(&mut self, el: &ActiveEventLoop) {
        let p = self.pads.read();
        if !self.focused || !(p.up || p.down || p.left || p.right || p.confirm || p.back || p.close) {
            return;
        }
        if !std::mem::replace(&mut self.model.pad, true) {
            // Not from wherever the mouse pointer happened to rest.
            self.model.hover = None;
        }
        self.dirty = true;
        let hover = self.model.hover;
        if p.up || p.down {
            self.model.step(0.0, if p.down { 1.0 } else { -1.0 });
        } else if p.left || p.right {
            match hover {
                Some(Hit::Setting(i)) => self.model.cycle(i, p.left),
                _ => self.model.step(if p.right { 1.0 } else { -1.0 }, 0.0),
            }
        } else if p.confirm {
            match hover {
                Some(h) => self.press(el, h, false),
                None => self.model.step(0.0, 1.0),
            }
        } else if p.close {
            self.play(el);
        } else if p.back {
            el.exit();
        }
    }

    fn press(&mut self, el: &ActiveEventLoop, hit: Hit, back: bool) {
        self.model.message.clear();
        match hit {
            Hit::Setting(i) => self.model.cycle(i, back),
            Hit::Job(j) if !back => self.model.start(j),
            Hit::Job(_) => {}
            Hit::ShowAtStart => {
                self.model.show_at_start = !self.model.show_at_start;
                set_wanted(&self.model.folder, self.model.show_at_start);
            }
            Hit::Play => self.play(el),
            Hit::Quit => el.exit(),
        }
        self.dirty = true;
    }

    fn play(&mut self, el: &ActiveEventLoop) {
        if !self.model.installed() || self.model.running.is_some() {
            return;
        }
        match spawn_game(&self.model.folder) {
            Ok(c) => {
                self.game = Some(c);
                el.exit();
            }
            Err(e) => self.model.message = format!("Could not start the game: {e}"),
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attrs = crate::icon::with_icon(Window::default_attributes())
            .with_title("Shadow of Rome: Reforged")
            .with_inner_size(LogicalSize::new(W as f64, H as f64))
            .with_resizable(false);
        let window = match el.create_window(attrs) {
            Ok(w) => Rc::new(w),
            Err(e) => {
                self.result = Err(format!("could not open the launcher window: {e}"));
                el.exit();
                return;
            }
        };
        let surface = softbuffer::Context::new(window.clone())
            .and_then(|ctx| softbuffer::Surface::new(&ctx, window.clone()));
        match surface {
            Ok(s) => self.surface = Some(s),
            Err(e) => {
                self.result = Err(format!("could not draw the launcher window: {e}"));
                el.exit();
                return;
            }
        }
        self.window = Some(window);
        self.dirty = true;
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _id: WindowId, ev: WindowEvent) {
        match ev {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::Focused(on) => self.focused = on,
            WindowEvent::RedrawRequested => self.redraw(),
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => self.dirty = true,
            WindowEvent::CursorMoved { position, .. } => {
                self.cursor = (position.x as f32, position.y as f32);
                let h = self.under_mouse();
                if h != self.model.hover {
                    self.model.hover = h;
                    self.dirty = true;
                }
            }
            WindowEvent::MouseInput { state: ElementState::Pressed, button, .. } => match button {
                MouseButton::Left => self.click(el, false),
                MouseButton::Right => self.click(el, true),
                _ => {}
            },
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => match event.logical_key {
                Key::Named(NamedKey::Enter) => self.play(el),
                Key::Named(NamedKey::Escape) => el.exit(),
                _ => {}
            },
            _ => {}
        }
    }

    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        self.controller(el);
        if self.model.poll() {
            self.dirty = true;
        }
        if self.dirty {
            if let Some(w) = &self.window {
                w.request_redraw();
            }
        }
        el.set_control_flow(ControlFlow::WaitUntil(Instant::now() + PAD_POLL));
    }
}

/// Physical pixels per logical one, and where the launcher starts: all of
/// it stays in the window, in the middle, whatever shape that was given
/// (SteamOS makes windows fill the screen).
fn fit(size: winit::dpi::PhysicalSize<u32>) -> (f32, f32, f32) {
    let (w, h) = (size.width as f32, size.height as f32);
    let s = (w / W).min(h / H).max(0.1);
    (s, ((w - W * s) / 2.0).max(0.0).floor(), ((h - H * s) / 2.0).max(0.0).floor())
}

/// Shows the launcher until the player presses Play (the game starts as
/// its own process) or closes it.
pub fn run(folder: PathBuf) -> Result<(), String> {
    let el = EventLoop::new().map_err(|e| e.to_string())?;
    let mut app = App {
        model: Model::new(folder),
        fonts: Fonts::new(),
        window: None,
        surface: None,
        cursor: (0.0, 0.0),
        dirty: true,
        pads: Pads {
            pads: crate::gamepad::Gamepads::new(Default::default(), Default::default()),
            was: Default::default(),
            again: Instant::now(),
        },
        focused: true,
        game: None,
        result: Ok(()),
    };
    el.run_app(&mut app).map_err(|e| e.to_string())?;
    let (wine, game, result) = (app.model.wine, app.game.take(), std::mem::replace(&mut app.result, Ok(())));
    // Its window and controllers too: they are the game's now.
    drop(app);
    // Steam takes the game for closed when the program it started is gone,
    // so under Proton the launcher stays, without a window, until then.
    if let (true, Some(mut g)) = (wine, game) {
        let _ = g.wait();
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ini_value_replaced_in_place_and_appended() {
        let t = "# c\nmode = windowed\n# aspect: x\naspect = 16:9\n";
        let t = set_ini_value(t, "aspect", "21:9");
        assert_eq!(t, "# c\nmode = windowed\n# aspect: x\naspect = 21:9\n");
        let t = set_ini_value(&t, "vsync", "on");
        assert!(t.ends_with("vsync = on\n"));
        // A commented-out key is not the key.
        let t = set_ini_value("# fps_cap = 5\n", "fps_cap", "60");
        assert_eq!(t, "# fps_cap = 5\nfps_cap = 60\n");
    }

    #[test]
    fn unknown_values_stay_selectable() {
        let dir = std::env::temp_dir().join(format!("sor-launcher-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("display.ini"), "fps_cap = 90\nvsync = fast\n").unwrap();
        let m = Model::new(dir.clone());
        let fps = m.settings.iter().find(|s| s.key == "fps_cap").unwrap();
        assert_eq!(fps.values[fps.cur].0, "90");
        let vs = m.settings.iter().find(|s| s.key == "vsync").unwrap();
        assert_eq!(vs.values[vs.cur].0, "fast");
        assert!(wanted(&dir));
        set_wanted(&dir, false);
        assert!(!wanted(&dir));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn controller_reaches_everything() {
        let mut m = Model::new(std::env::temp_dir().join("sor-launcher-none"));
        m.status.installed = Ok(());
        m.wine = false;
        m.draw(&Fonts::new(), 1.0);
        m.step(0.0, 1.0);
        assert_eq!(m.hover, Some(Hit::Play), "the first press lands on Play");
        // Walk everywhere the four directions lead.
        let all = [(0.0, 1.0), (0.0, -1.0), (1.0, 0.0), (-1.0, 0.0)];
        let mut seen = vec![Hit::Play];
        let mut i = 0;
        while i < seen.len() {
            for (dx, dy) in all {
                // Sideways on a setting changes its value instead.
                if dx != 0.0 && matches!(seen[i], Hit::Setting(_)) {
                    continue;
                }
                m.hover = Some(seen[i]);
                m.step(dx, dy);
                let h = m.hover.unwrap();
                if !seen.contains(&h) {
                    seen.push(h);
                }
            }
            i += 1;
        }
        for (_, h) in &m.hits {
            assert!(seen.contains(h), "{h:?} cannot be reached with a controller");
        }
        m.hover = Some(Hit::Play);
        m.step(0.0, -1.0);
        assert!(matches!(m.hover, Some(Hit::Job(_))), "up from Play stays on its side");
        // Down the settings and back up is one row at a time.
        m.hover = Some(Hit::Setting(3));
        m.step(0.0, 1.0);
        assert_eq!(m.hover, Some(Hit::Setting(4)));
        m.step(0.0, -1.0);
        assert_eq!(m.hover, Some(Hit::Setting(3)));
        // And out of the settings again: from the last row to Play.
        m.hover = Some(Hit::ShowAtStart);
        m.step(1.0, 0.0);
        assert!(matches!(m.hover, Some(Hit::Quit | Hit::Play)));
    }

    #[test]
    fn job_output_keeps_the_newest_line() {
        let last = Arc::new(Mutex::new(String::new()));
        let text: &[u8] = b"Setup\n\r  Copying:   1%  \r  Copying:   2%  ";
        keep_last_line(text, last.clone()).join().unwrap();
        assert_eq!(*last.lock().unwrap(), "Copying:   2%");
        keep_last_line(&b"reforged: no space\n"[..], last.clone()).join().unwrap();
        assert_eq!(*last.lock().unwrap(), "reforged: no space");
    }

    /// Draws the launcher into launcher-preview.png (target dir) to look at.
    #[test]
    fn draws_preview() {
        let dir = std::env::temp_dir().join(format!("sor-launcher-shot-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut m = Model::new(dir.clone());
        m.status.installed = Ok(());
        m.status.movies = true;
        m.hover = Some(Hit::Setting(2));
        let fonts = Fonts::new();
        let c = m.draw(&fonts, 1.0);
        assert!(m.hits.iter().any(|(_, h)| *h == Hit::Play));
        let out = std::env::var("SOR_LAUNCHER_SHOT").map(PathBuf::from).unwrap_or_else(|_| dir.join("launcher.png"));
        let f = std::fs::File::create(&out).unwrap();
        let mut e = png::Encoder::new(std::io::BufWriter::new(f), c.w, c.h);
        e.set_color(png::ColorType::Rgba);
        e.set_depth(png::BitDepth::Eight);
        e.write_header().unwrap().write_image_data(&c.straight()).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }
}
