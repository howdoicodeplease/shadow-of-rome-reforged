//! One-key bug report: the ` key (the one under Esc) saves everything needed
//! to look at a problem away from this PC into one new folder,
//! `bugreports/<UTC time>_f<game frame>/` beside `display.ini`:
//!
//! * `report.txt`: build ID (CRC-32 and size of the exe), which launcher
//!   started it, time, game frame, the game's place (area, scene, chapter),
//!   picture settings and screen effects, the frame counter's numbers, the
//!   `SOR_*` environment, and how to replay what is here;
//! * `screenshot.png`: the last picture shown, full size;
//! * `snapshot.sorsnap`: an F5-style snapshot of this moment (loads with
//!   F6 if copied over `quick.sorsnap`, or headless with `--snap-in`);
//!   taken as soon as the game allows one (not during a movie or a card
//!   save), `snapshot-missing.txt` says why if it never could;
//! * `gfx.sorgfx.zst`: the last several seconds of graphics input (see
//!   `sor_gfx::record::Ring`), ending where the snapshot starts;
//!   `gfx-replay` plays it;
//! * `settings/`: copies of display.ini, controls.ini, controller.ini,
//!   debug.ini and saves.ini;
//! * `log.txt`: the start and the end of the launcher's log so far.
//!
//! `bugreports/latest.txt` names the newest folder. The ring buffer costs
//! memory: it holds 1 to 1.5 times `SOR_BUGREPORT_SECONDS` (default 8, 0
//! turns it off), about 0.5 MB a frame in gameplay, at most
//! `SOR_BUGREPORT_MB` (default 512). Nothing here changes what the game
//! does; the recording is packed on a worker thread (several seconds).

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;
use std::sync::OnceLock;

/// The key that saves a report.
pub const KEY: winit::keyboard::KeyCode = winit::keyboard::KeyCode::Backquote;

/// How long a report waits for a moment a snapshot can be taken: 5 s.
const SNAP_PATIENCE: u64 = 300;

/// Settings files copied into a report.
const SETTINGS: [&str; 5] = ["display.ini", "controls.ini", "controller.ini", "debug.ini", "saves.ini"];

/// Gfx recordings older than the newest this many reports are deleted
/// (their small files stay).
const KEEP_GFX: usize = 8;

pub struct BugReports {
    root: PathBuf,
    game_dir: PathBuf,
    /// A report whose snapshot is still to be taken, and until which tick.
    pending: Option<(PathBuf, u64)>,
    /// Writers still running; each says what it did.
    writing: Vec<Receiver<String>>,
}

/// The build's identity: CRC-32 and size of the running exe, worked out
/// once (on a worker thread from [`BugReports::new`]).
static BUILD: OnceLock<String> = OnceLock::new();

pub fn build_id() -> String {
    BUILD
        .get_or_init(|| {
            let Ok(exe) = std::env::current_exe() else { return "unknown".into() };
            match std::fs::read(&exe) {
                Ok(b) => {
                    let mut c = flate2::Crc::new();
                    c.update(&b);
                    format!("{:08x}-{}", c.sum(), b.len())
                }
                Err(_) => "unknown".into(),
            }
        })
        .clone()
}

/// Seconds since 1970 as `YYYY-MM-DD_HH-MM-SS` (UTC).
pub fn utc_stamp(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    // Civil date from days (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}_{:02}-{:02}-{:02}", rem / 3600, rem / 60 % 60, rem % 60)
}

/// What the game hands over at the key press.
pub struct Capture {
    pub frame: u64,
    pub ticks: u64,
    /// Lines for report.txt's "Game" and "Picture" parts.
    pub game: String,
    pub picture: String,
    /// The frame counter's lines.
    pub fps: Vec<String>,
    /// The last picture: width, height, RGBA.
    pub screenshot: Option<(u32, u32, Vec<u8>)>,
    /// The ring buffer and how many frames it holds.
    pub gfx: Option<(Vec<u8>, u32)>,
    /// The snapshot, if one could be taken right away.
    pub snapshot: Option<Vec<u8>>,
}

impl BugReports {
    pub fn new(game_dir: &Path) -> Self {
        std::thread::spawn(|| println!("reforged: build {}", build_id()));
        BugReports { root: game_dir.join("bugreports"), game_dir: game_dir.to_path_buf(), pending: None, writing: Vec::new() }
    }

    /// The ring buffer's length and memory limit from the environment.
    pub fn ring_config() -> (u32, usize) {
        let secs = std::env::var("SOR_BUGREPORT_SECONDS").ok().and_then(|v| v.trim().parse().ok()).unwrap_or(8);
        let mb: usize = std::env::var("SOR_BUGREPORT_MB").ok().and_then(|v| v.trim().parse().ok()).unwrap_or(512);
        (secs, mb << 20)
    }

    /// Whether a snapshot is still wanted for the last report.
    pub fn wants_snapshot(&self) -> bool {
        self.pending.is_some()
    }

    /// Starts writing a report; returns its folder name for the toast.
    pub fn start(&mut self, c: Capture) -> String {
        let when = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let name = format!("{}_f{}", utc_stamp(when), c.frame);
        let folder = self.root.join(&name);
        self.pending = c.snapshot.is_none().then(|| (folder.clone(), c.ticks + SNAP_PATIENCE));
        let (tx, rx) = std::sync::mpsc::channel();
        let root = self.root.clone();
        let game_dir = self.game_dir.clone();
        let name2 = name.clone();
        std::thread::spawn(move || {
            let r = write_report(&root, &game_dir, &folder, &name2, when, c);
            let _ = tx.send(match r {
                Ok(()) => format!("Bug report saved: bugreports\\{name2}"),
                Err(e) => format!("Bug report failed: {e}"),
            });
        });
        self.writing.push(rx);
        name
    }

    /// Called after each tick with a snapshot attempt's result while
    /// [`BugReports::wants_snapshot`]; and to collect finished writers'
    /// messages for the toast.
    pub fn snapshot(&mut self, ticks: u64, snap: Result<Vec<u8>, String>) {
        let Some((folder, deadline)) = self.pending.clone() else { return };
        match snap {
            Ok(bytes) => {
                self.pending = None;
                std::thread::spawn(move || {
                    let _ = std::fs::create_dir_all(&folder);
                    let _ = std::fs::write(folder.join("snapshot.sorsnap"), bytes);
                    let _ = std::fs::remove_file(folder.join("snapshot-pending.txt"));
                });
            }
            Err(why) if ticks >= deadline => {
                self.pending = None;
                std::thread::spawn(move || {
                    let _ = std::fs::create_dir_all(&folder);
                    let _ = std::fs::write(
                        folder.join("snapshot-missing.txt"),
                        format!("No snapshot: the game did not allow one within 5 s of the key press ({why}).\n"),
                    );
                    let _ = std::fs::remove_file(folder.join("snapshot-pending.txt"));
                });
            }
            Err(_) => {}
        }
    }

    /// Messages from writers that finished.
    pub fn finished(&mut self) -> Vec<String> {
        let mut out = Vec::new();
        self.writing.retain(|rx| match rx.try_recv() {
            Ok(m) => {
                out.push(m);
                false
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => true,
            Err(_) => false,
        });
        out
    }
}

pub(crate) fn write_png(path: &Path, w: u32, h: u32, rgba: &[u8]) -> Result<(), String> {
    let f = std::fs::File::create(path).map_err(|e| e.to_string())?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(f), w, h);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut wr = enc.write_header().map_err(|e| e.to_string())?;
    wr.write_image_data(rgba).map_err(|e| e.to_string())
}

/// The first and last lines of the launcher's log (`SOR_LOG`).
fn log_excerpt() -> Option<String> {
    let path = std::env::var_os("SOR_LOG")?;
    let text = std::fs::read(&path).ok()?;
    let text = String::from_utf8_lossy(&text);
    let lines: Vec<&str> = text.lines().collect();
    let mut out = format!("{} ({} lines)\n", Path::new(&path).display(), lines.len());
    if lines.len() <= 400 {
        for l in &lines {
            out.push_str(l);
            out.push('\n');
        }
    } else {
        for l in &lines[..60] {
            out.push_str(l);
            out.push('\n');
        }
        let _ = writeln!(out, "... {} lines left out ...", lines.len() - 400);
        for l in &lines[lines.len() - 340..] {
            out.push_str(l);
            out.push('\n');
        }
    }
    Some(out)
}

fn write_report(root: &Path, game_dir: &Path, folder: &Path, name: &str, when: u64, c: Capture) -> Result<(), String> {
    std::fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    let mut t = String::new();
    let exe = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default();
    let _ = writeln!(t, "Shadow of Rome: Reforged bug report {name}");
    let _ = writeln!(t, "time (UTC)  {}", utc_stamp(when).replace('_', " "));
    let _ = writeln!(t, "build       {}", build_id());
    let _ = writeln!(t, "exe         {exe}");
    let launcher = std::env::var("SOR_LAUNCHER").unwrap_or_else(|_| "(started directly, not from a .bat)".into());
    let _ = writeln!(t, "launcher    {launcher}");
    let _ = writeln!(t, "game frame  {}  (ticks this run {})", c.frame, c.ticks);
    let _ = writeln!(t, "\n[game]\n{}", c.game.trim_end());
    let _ = writeln!(t, "\n[picture]\n{}", c.picture.trim_end());
    let _ = writeln!(t, "\n[frame counter]");
    for l in c.fps.iter().filter(|l| !l.is_empty()) {
        let _ = writeln!(t, "{l}");
    }
    // Where the GPU's time goes, by renderer step (`sor_render::gpu_prof`).
    let gpu = sor_render::gpu_profile_text();
    if !gpu.is_empty() {
        let _ = writeln!(t, "{gpu}");
    }
    // How many ticks the PC renderer drew, and why the others went the
    // original way.
    let pc = sor_render::pc_frame_text();
    if !pc.is_empty() {
        let _ = writeln!(t, "{pc}");
    }
    // What the renderer still read from PS2 (GS) memory: must be 0 before
    // the memory model can be removed.
    let _ = writeln!(t, "{}", sor_render::gsmem_text());
    let _ = writeln!(t, "\n[environment]");
    let mut env: Vec<(String, String)> = std::env::vars().filter(|(k, _)| k.starts_with("SOR_")).collect();
    env.sort();
    for (k, v) in env {
        let _ = writeln!(t, "{k}={v}");
    }
    let mut problems = Vec::new();
    let _ = writeln!(t, "\n[files]");
    if let Some((w, h, px)) = &c.screenshot {
        match write_png(&folder.join("screenshot.png"), *w, *h, px) {
            Ok(()) => {
                let _ = writeln!(t, "screenshot.png    the last picture shown, {w}x{h} (about 2 frames behind the snapshot)");
            }
            Err(e) => problems.push(format!("screenshot: {e}")),
        }
    } else {
        problems.push("screenshot: no picture yet".into());
    }
    if c.snapshot.is_some() {
        let _ = writeln!(t, "snapshot.sorsnap  this moment (frame {}), F5 format", c.frame);
    } else {
        let _ = writeln!(t, "snapshot.sorsnap  taken at the first frame the game allowed after the key (see snapshot-missing.txt if absent)");
        let _ = std::fs::write(folder.join("snapshot-pending.txt"), "The snapshot is being waited for.\n");
    }
    if let Some(s) = &c.snapshot {
        if let Err(e) = std::fs::write(folder.join("snapshot.sorsnap"), s) {
            problems.push(format!("snapshot: {e}"));
        }
    }
    let ring_frames = c.gfx.as_ref().map(|g| g.1);
    match &c.gfx {
        Some((bytes, frames)) => {
            let raw = bytes.len();
            let packed = ruzstd::encoding::compress_to_vec(&bytes[..], ruzstd::encoding::CompressionLevel::Fastest);
            match std::fs::write(folder.join("gfx.sorgfx.zst"), &packed) {
                Ok(()) => {
                    let _ = writeln!(
                        t,
                        "gfx.sorgfx.zst    graphics input for the {frames} frames before the snapshot (frames {}..{} of the game), {} MB ({} MB unpacked)",
                        c.frame.saturating_sub(u64::from(*frames)),
                        c.frame.saturating_sub(1),
                        packed.len() >> 20,
                        raw >> 20
                    );
                }
                Err(e) => problems.push(format!("gfx: {e}")),
            }
        }
        None => problems.push("gfx: ring buffer off or empty (SOR_BUGREPORT_SECONDS)".into()),
    }
    let sdir = folder.join("settings");
    let _ = std::fs::create_dir_all(&sdir);
    let mut copied = Vec::new();
    for f in SETTINGS {
        if std::fs::copy(game_dir.join(f), sdir.join(f)).is_ok() {
            copied.push(f);
        }
    }
    let _ = writeln!(t, "settings/         {}", copied.join(", "));
    if let Some(log) = log_excerpt() {
        if std::fs::write(folder.join("log.txt"), log).is_ok() {
            let _ = writeln!(t, "log.txt           start and end of the launcher's log");
        }
    }
    if !problems.is_empty() {
        let _ = writeln!(t, "\n[problems]");
        for p in &problems {
            let _ = writeln!(t, "{p}");
        }
    }
    let _ = writeln!(t, "\n[replay]");
    let _ = writeln!(t, "graphics: gfx-replay gfx.sorgfx.zst --out shots   (frame 0 = game frame {}; add --wide / --aspect as in [picture])", c.frame.saturating_sub(u64::from(ring_frames.unwrap_or(0))));
    let _ = writeln!(t, "game:     sor-boot / boot-shot ... --snap-in snapshot.sorsnap   (or copy over saves\\snapshots\\quick.sorsnap and press F6)");
    std::fs::write(folder.join("report.txt"), &t).map_err(|e| e.to_string())?;
    let _ = std::fs::write(root.join("latest.txt"), format!("{name}\n"));
    prune(root);
    Ok(())
}

/// Deletes the big gfx recordings of all but the newest [`KEEP_GFX`]
/// reports.
fn prune(root: &Path) {
    let Ok(rd) = std::fs::read_dir(root) else { return };
    let mut names: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.join("report.txt").exists()).collect();
    names.sort();
    let n = names.len();
    for p in names.into_iter().take(n.saturating_sub(KEEP_GFX)) {
        let _ = std::fs::remove_file(p.join("gfx.sorgfx.zst"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stamps() {
        assert_eq!(utc_stamp(0), "1970-01-01_00-00-00");
        assert_eq!(utc_stamp(1_797_103_732), "2026-12-12_19-28-52");
        assert_eq!(utc_stamp(951_782_400), "2000-02-29_00-00-00");
    }
}
