//! Load Game: the PC save list.
//!
//! When the title's Load Game is chosen the game's load screen (memory
//! card slots, a ten-line file list) does not open: `sor_machine::pcsave`
//! holds the title and sets `browser_open`, and this list is drawn over
//! the title instead. It shows every save in the save folder, newest first:
//! the game's ten card files and the quick save snapshots, each with the
//! picture kept when it was made, its date, difficulty, place in the story
//! and play time.
//!
//! Up / Down (d-pad, stick, arrows) or the pointer pick a line; Cross,
//! Enter or a click loads it (the list then stays up, that line lit, with
//! "Loading", taking no buttons, until the game is in); Triangle / Circle
//! / Esc / Backspace / a right click / the Back button go back. A card file
//! is read by the game's own load, with no screen ([`Pick::File`]); a
//! snapshot is handed to the host ([`SaveBrowser::take_snapshot`]) and the
//! title goes back to its menu under it.
//!
//! Each save's details are in `save-info/fileN.ini` beside the card (from
//! `sor_machine::pcsave`), its picture in `save-info/fileN.png` (written
//! here, from the frame kept when the mission ended). Snapshots keep their
//! picture beside them (`snapshots/quick.png`). Saves made before any of
//! this show what the card's own index has.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, UNIX_EPOCH};

use sor_machine::pcsave::{self, Pick};
use sor_machine::Machine;

use crate::input::btn;
use crate::ui::{rgb, Canvas, Face, Fonts, Rgba};

/// Thumbnail size, 16:9.
pub const THUMB_W: u32 = 320;
pub const THUMB_H: u32 = 180;

/// A picture kept for a save: RGBA8, [`THUMB_W`] x [`THUMB_H`].
#[derive(Clone)]
pub struct Thumb(pub Vec<u8>);

impl Thumb {
    /// Scales a frame (RGBA8, `w` x `h`) down to a thumbnail, cropping
    /// the middle to 16:9.
    pub fn from_frame(w: u32, h: u32, px: &[u8]) -> Option<Thumb> {
        if w == 0 || h == 0 || px.len() < (w * h * 4) as usize {
            return None;
        }
        // The 16:9 middle of the frame.
        let (cw, ch) = if w * 9 > h * 16 { (h * 16 / 9, h) } else { (w, w * 9 / 16) };
        let (x0, y0) = ((w - cw) / 2, (h - ch) / 2);
        let mut out = vec![0u8; (THUMB_W * THUMB_H * 4) as usize];
        // Box filter: average the source pixels under each one.
        for ty in 0..THUMB_H {
            let sy0 = y0 + ty * ch / THUMB_H;
            let sy1 = (y0 + (ty + 1) * ch / THUMB_H).max(sy0 + 1);
            for tx in 0..THUMB_W {
                let sx0 = x0 + tx * cw / THUMB_W;
                let sx1 = (x0 + (tx + 1) * cw / THUMB_W).max(sx0 + 1);
                let mut acc = [0u32; 3];
                let mut n = 0;
                for sy in sy0..sy1.min(h) {
                    for sx in sx0..sx1.min(w) {
                        let o = ((sy * w + sx) * 4) as usize;
                        for i in 0..3 {
                            acc[i] += u32::from(px[o + i]);
                        }
                        n += 1;
                    }
                }
                let o = ((ty * THUMB_W + tx) * 4) as usize;
                for i in 0..3 {
                    out[o + i] = (acc[i] / n.max(1)) as u8;
                }
                out[o + 3] = 255;
            }
        }
        Some(Thumb(out))
    }

    /// Writes it as a PNG (through a temporary file).
    pub fn write(&self, path: &Path) -> Result<(), String> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        }
        let tmp = path.with_extension("png.tmp");
        {
            let f = std::fs::File::create(&tmp).map_err(|e| e.to_string())?;
            let mut enc = png::Encoder::new(std::io::BufWriter::new(f), THUMB_W, THUMB_H);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            let mut w = enc.write_header().map_err(|e| e.to_string())?;
            w.write_image_data(&self.0).map_err(|e| e.to_string())?;
        }
        std::fs::rename(&tmp, path).map_err(|e| e.to_string())
    }

    pub fn read(path: &Path) -> Option<Thumb> {
        let f = std::fs::File::open(path).ok()?;
        let mut dec = png::Decoder::new(std::io::BufReader::new(f));
        dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
        let mut r = dec.read_info().ok()?;
        let mut buf = vec![0; r.output_buffer_size()?];
        let info = r.next_frame(&mut buf).ok()?;
        let (w, h) = (info.width, info.height);
        let rgba: Vec<u8> = match info.color_type {
            png::ColorType::Rgba => buf[..(w * h * 4) as usize].to_vec(),
            png::ColorType::Rgb => buf[..(w * h * 3) as usize].chunks(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect(),
            _ => return None,
        };
        if (w, h) == (THUMB_W, THUMB_H) {
            Some(Thumb(rgba))
        } else {
            Thumb::from_frame(w, h, &rgba)
        }
    }
}

/// What a line of the list loads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    /// A card file (0..10).
    Card(u8),
    /// A snapshot file.
    Snapshot(PathBuf),
    /// A save on the shelf (more than ten saves, `sor_machine::shelf`).
    Shelf(String),
}

/// One line of the list.
#[derive(Clone)]
pub struct Entry {
    pub source: Source,
    /// "Save 3", "Quick save".
    pub title: String,
    pub place: String,
    pub level: String,
    /// Play time in seconds, when known.
    pub play_secs: Option<u32>,
    /// Seconds since 1970, when known.
    pub time: Option<u64>,
    pub thumb: Option<Thumb>,
}

/// Every save in the save folder, newest first; with `shelf`, the saves
/// on the shelf too.
pub fn scan(save_root: &Path, shelf: bool) -> Vec<Entry> {
    let mut v = Vec::new();
    let card_path = save_root.join("card1").join(pcsave::CARD_FILE);
    if let Ok(bytes) = std::fs::read(&card_path) {
        for s in pcsave::slots(&bytes) {
            let info = pcsave::read_info(save_root, s.file);
            let (place, level, time) = match &info {
                Some(i) => (i.place.clone(), i.level.clone(), Some(i.time).filter(|&t| t > 0)),
                None => (String::new(), pcsave::base_level_name(s.base_level).to_string(), None),
            };
            v.push(Entry {
                source: Source::Card(s.file),
                title: format!("Save {}", s.file + 1),
                place,
                level,
                play_secs: Some(s.play_frames / 60),
                time,
                thumb: Thumb::read(&pcsave::info_path(save_root, s.file, "png")),
            });
        }
    }
    if shelf {
        for s in sor_machine::shelf::list(save_root) {
            let (place, level, time) = match &s.info {
                Some(i) => (i.place.clone(), i.level.clone(), Some(i.time).filter(|&t| t > 0)),
                None => (String::new(), pcsave::base_level_name(s.entry[1]).to_string(), None),
            };
            v.push(Entry {
                source: Source::Shelf(s.id.clone()),
                title: "Shelved save".into(),
                place,
                level,
                play_secs: Some(sor_machine::shelf::entry_play_frames(&s.entry) / 60),
                time,
                thumb: Thumb::read(&s.picture()),
            });
        }
    }
    let snaps = save_root.join("snapshots");
    for (name, title) in [("quick", "Quick save"), ("quick.prev", "Previous quick save")] {
        let p = snaps.join(format!("{name}.sorsnap"));
        if !p.is_file() {
            continue;
        }
        v.push(Entry {
            source: Source::Snapshot(p.clone()),
            title: title.to_string(),
            place: String::new(),
            level: String::new(),
            play_secs: None,
            // When it was taken (its header), else the file's date.
            time: crate::snapshots::info(&p).map(|(t, _)| t).filter(|&t| t > 0).or_else(|| mtime(&p)),
            thumb: Thumb::read(&snaps.join(format!("{name}.png"))),
        });
    }
    // Newest first; saves with no date last, by number.
    v.sort_by(|a, b| b.time.cmp(&a.time));
    v
}

fn mtime(p: &Path) -> Option<u64> {
    let t = std::fs::metadata(p).ok()?.modified().ok()?;
    Some(t.duration_since(UNIX_EPOCH).ok()?.as_secs())
}

/// The local date and time of `secs`, as "12 Dec 2026, 16:05".
pub fn local_time(secs: u64) -> String {
    let off = local_offset_secs();
    let t = secs as i64 + off;
    let days = t.div_euclid(86_400);
    let rem = t.rem_euclid(86_400);
    let (y, m, d) = civil(days);
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    format!("{d} {} {y}, {:02}:{:02}", MONTHS[(m - 1) as usize], rem / 3600, rem % 3600 / 60)
}

/// The local time zone's offset from UTC, in seconds.
#[cfg(windows)]
fn local_offset_secs() -> i64 {
    // GetTimeZoneInformation without a binding: the offset is what the
    // `tzutil`-free way gives, the TZ the C runtime sees. Fall back to the
    // difference Windows' own clock shows through `std`, which is UTC; so
    // ask PowerShell once and keep it.
    use std::sync::OnceLock;
    static OFF: OnceLock<i64> = OnceLock::new();
    *OFF.get_or_init(|| {
        if crate::proton::wine() {
            let now = std::time::SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
            return crate::proton::utc_offset(now).unwrap_or(0);
        }
        let out = std::process::Command::new("powershell")
            .args(["-NoProfile", "-Command", "[int][TimeZoneInfo]::Local.GetUtcOffset([DateTime]::Now).TotalSeconds"])
            .creation_flags_hidden()
            .output();
        out.ok().and_then(|o| String::from_utf8_lossy(&o.stdout).trim().parse().ok()).unwrap_or(0)
    })
}

#[cfg(not(windows))]
fn local_offset_secs() -> i64 {
    use std::sync::OnceLock;
    static OFF: OnceLock<i64> = OnceLock::new();
    *OFF.get_or_init(|| {
        std::process::Command::new("date")
            .arg("+%z")
            .output()
            .ok()
            .and_then(|o| {
                let s = String::from_utf8_lossy(&o.stdout).trim().to_string();
                let sign = if s.starts_with('-') { -1 } else { 1 };
                let d = s.trim_start_matches(['+', '-']);
                let h: i64 = d.get(0..2)?.parse().ok()?;
                let m: i64 = d.get(2..4)?.parse().ok()?;
                Some(sign * (h * 3600 + m * 60))
            })
            .unwrap_or(0)
    })
}

#[cfg(windows)]
trait HiddenWindow {
    fn creation_flags_hidden(&mut self) -> &mut Self;
}

#[cfg(windows)]
impl HiddenWindow for std::process::Command {
    fn creation_flags_hidden(&mut self) -> &mut Self {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW
        self.creation_flags(0x0800_0000)
    }
}

/// Days since 1970-01-01 to (year, month, day).
fn civil(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

fn play_time(secs: u32) -> String {
    format!("{}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60)
}

// Layout, as shares of the game's 4:3 menu picture.
const PANEL: [f32; 4] = [0.06, 0.07, 0.88, 0.86];
const HEAD_Y: f32 = 0.135;
const LIST_Y: f32 = 0.19;
const ROW_H: f32 = 0.148;
const ROWS: usize = 4;
const FOOT_Y: f32 = 0.895;
/// The Back button (x, y, w, h), bottom left of the panel.
const BACK_BOX: [f32; 4] = [PANEL[0] + 0.02, FOOT_Y - 0.035, 0.2, 0.06];

const INK: Rgba = rgb(0xf3ecdf, 1.0);
const SOFT: Rgba = rgb(0xd8ccb6, 0.9);
const FAINT: Rgba = rgb(0xbfae92, 0.75);
const GOLD: Rgba = rgb(0xe0b25c, 1.0);
const SHADOW: Rgba = [0.0, 0.0, 0.0, 0.6];

pub struct SaveBrowser {
    fonts: Fonts,
    /// The list is up.
    pub active: bool,
    save_root: Option<PathBuf>,
    entries: Vec<Entry>,
    cursor: usize,
    top: usize,
    /// Buttons held last tick (for edges and repeat).
    held: u16,
    next: Option<Instant>,
    /// A snapshot picked, for the host to load.
    snapshot: Option<PathBuf>,
    dirty: bool,
    painted: Option<(u32, u32, [i32; 4])>,
    /// The frame kept when the last mission ended, for the next save.
    pub pending_thumb: Option<Thumb>,
    /// A save was picked and the game is loading it: the list stays up
    /// with that line lit and "Loading", and takes every button, until
    /// the game has left the title.
    loading: Option<Loading>,
    /// Esc / Backspace / right click asked to close the list.
    back_asked: bool,
    /// The pointer is over the Back button (drawn lit).
    back_hot: bool,
}

/// The wait after a pick (see [`SaveBrowser::loading`]).
struct Loading {
    since: Instant,
    /// The title's frame count last seen, and ticks it has not moved.
    title_frames: u64,
    title_still: u32,
    /// Ticks the title kept drawing after the game's load finished.
    title_after_load: u32,
    /// The dots' step, to repaint as they move.
    dots: u32,
}

/// Ticks with no title frame before the title counts as gone.
const TITLE_GONE_TICKS: u32 = 6;
/// Ticks the title may keep drawing once the save is read (its own
/// fade-out on the way into the game) before it counts as back at its
/// menu (a load that ended without going in).
const TITLE_AFTER_LOAD_TICKS: u32 = 240;
/// Never wait longer than this behind "Loading" (the game's own screens
/// then show as before).
const LOADING_MAX: Duration = Duration::from_secs(45);

impl SaveBrowser {
    pub fn new(save_root: Option<PathBuf>) -> SaveBrowser {
        // The time zone, found once and early (it may ask the system).
        std::thread::spawn(|| {
            local_offset_secs();
        });
        SaveBrowser {
            fonts: Fonts::new(),
            active: false,
            save_root,
            entries: Vec::new(),
            cursor: 0,
            top: 0,
            held: 0,
            next: None,
            snapshot: None,
            dirty: true,
            painted: None,
            pending_thumb: None,
            loading: None,
            back_asked: false,
            back_hot: false,
        }
    }

    /// Turns the list on in the machine (with no save folder there is
    /// nothing to list and the game's own screen stays).
    pub fn install(&self, m: &mut Machine) {
        m.pc_save.browser = self.save_root.is_some();
    }

    /// The snapshot the player picked, once.
    pub fn take_snapshot(&mut self) -> Option<PathBuf> {
        self.snapshot.take()
    }

    /// Writes the kept picture for the save that just finished, if any.
    pub fn save_thumb(&mut self, file: u8, fallback: impl FnOnce() -> Option<Thumb>) {
        let Some(root) = &self.save_root else { return };
        let Some(t) = self.pending_thumb.take().or_else(fallback) else { return };
        let path = pcsave::info_path(root, file, "png");
        match t.write(&path) {
            Ok(()) => println!("reforged: save {} picture kept", file + 1),
            Err(e) => eprintln!("reforged: could not write {}: {e}", path.display()),
        }
    }

    /// Writes a snapshot's picture beside it (`quick.sorsnap` gets
    /// `quick.png`). For the snapshots' F5.
    pub fn snapshot_thumb(snapshot: &Path, t: &Thumb) {
        let path = snapshot.with_extension("png");
        if let Err(e) = t.write(&path) {
            eprintln!("reforged: could not write {}: {e}", path.display());
        }
    }

    /// Before a tick: opens with the game's request, steps the lit line,
    /// answers the game on a choice. Returns true while the list is up
    /// (the game's buttons are then held back).
    pub fn before_frame(&mut self, m: &mut Machine, pad: &sor_platform::pad::PadInput, pointer: Option<(f32, f32)>, moved: bool, clicked: bool) -> bool {
        if self.loading.is_some() {
            self.back_asked = false;
            return self.loading_step(m);
        }
        let want = m.pc_save.browser_open && m.pc_save.pick.is_none();
        if want && !self.active {
            self.open(m.pc_save.shelf_root.is_some());
        }
        if !want {
            if self.active {
                self.active = false;
                self.dirty = true;
            }
            return false;
        }
        let buttons = pad.buttons;
        let ly = pad.sticks[3] as i32 - 128;
        let mut dir = buttons & (btn::UP | btn::DOWN);
        if ly < -64 {
            dir |= btn::UP;
        } else if ly > 64 {
            dir |= btn::DOWN;
        }
        let edge = buttons & !self.held;
        let now = Instant::now();
        let step = if dir == 0 {
            self.next = None;
            0
        } else if dir != self.held & (btn::UP | btn::DOWN) {
            self.next = Some(now + Duration::from_millis(380));
            if dir & btn::UP != 0 { -1 } else { 1 }
        } else if self.next.is_some_and(|t| now >= t) {
            self.next = Some(now + Duration::from_millis(110));
            if dir & btn::UP != 0 { -1 } else { 1 }
        } else {
            0
        };
        self.held = (buttons & !(btn::UP | btn::DOWN)) | dir;
        if step != 0 && !self.entries.is_empty() {
            let n = self.entries.len() as i32;
            self.cursor = (self.cursor as i32 + step).clamp(0, n - 1) as usize;
            self.scroll_to_cursor();
            self.dirty = true;
        }
        let mut choose = edge & btn::CROSS != 0;
        let mut back = edge & (btn::TRIANGLE | btn::CIRCLE) != 0 || std::mem::take(&mut self.back_asked);
        let hot = pointer.is_some_and(|p| matches!(self.hit(p), Some(Hit::Back)));
        if hot != self.back_hot {
            self.back_hot = hot;
            self.dirty = true;
        }
        if let Some(p) = pointer {
            match self.hit(p) {
                Some(Hit::Row(i)) => {
                    if (moved || clicked) && i != self.cursor {
                        self.cursor = i;
                        self.dirty = true;
                    }
                    choose |= clicked;
                }
                Some(Hit::Up) if clicked => self.scroll(-1),
                Some(Hit::Down) if clicked => self.scroll(1),
                Some(Hit::Back) if clicked => back = true,
                _ => {}
            }
        }
        if back {
            println!("reforged: Load Game closed");
            m.pc_save.pick = Some(Pick::Cancel);
            self.active = false;
            self.dirty = true;
        } else if choose {
            if let Some(e) = self.entries.get(self.cursor) {
                println!("reforged: loading {}", e.title);
                let mut wait = true;
                match &e.source {
                    Source::Card(f) => m.pc_save.pick = Some(Pick::File(*f)),
                    Source::Shelf(id) => {
                        // Back into a file of the card first; the game's
                        // load then reads the index afresh.
                        let back = self.save_root.as_deref().map(|r| sor_machine::shelf::bring_back_into(m, r, id));
                        m.pc_save.pick = Some(match back {
                            Some(Ok(f)) => Pick::File(f),
                            Some(Err(e)) => {
                                eprintln!("reforged: could not load the shelved save: {e}");
                                wait = false;
                                Pick::Cancel
                            }
                            None => {
                                wait = false;
                                Pick::Cancel
                            }
                        });
                    }
                    Source::Snapshot(p) => {
                        // Loaded by the host at once, after this tick.
                        self.snapshot = Some(p.clone());
                        m.pc_save.pick = Some(Pick::Cancel);
                        wait = false;
                    }
                }
                if wait {
                    // Stay up, lit, until the game is in.
                    self.loading = Some(Loading { since: Instant::now(), title_frames: m.pc_save.title_frames, title_still: 0, title_after_load: 0, dots: 0 });
                    m.pc_save.load_error = false;
                } else {
                    self.active = false;
                }
                self.dirty = true;
            }
        }
        true
    }

    /// While a picked save loads: every button is held back, the list
    /// stays up with "Loading"; it goes once the title is gone and the
    /// game shows something new (an area, a scene, a movie), or the game
    /// has an error to show.
    fn loading_step(&mut self, m: &mut Machine) -> bool {
        let Some(l) = &mut self.loading else { return false };
        let tf = m.pc_save.title_frames;
        if tf == l.title_frames {
            l.title_still = l.title_still.saturating_add(1);
        } else {
            l.title_frames = tf;
            l.title_still = 0;
        }
        let dots = (l.since.elapsed().as_millis() / 300) as u32 % 4;
        if dots != l.dots {
            l.dots = dots;
            self.dirty = true;
        }
        if !m.pc_save.load_running() && l.title_still == 0 {
            l.title_after_load = l.title_after_load.saturating_add(1);
        }
        let t = sor_machine::transition::travel(m);
        let w = Wait {
            load_error: m.pc_save.load_error,
            list_again: m.pc_save.browser_open,
            title_gone: l.title_still >= TITLE_GONE_TICKS,
            shown: !t.covered && !t.darkening || t.movie,
            title_after_load: l.title_after_load,
            elapsed: l.since.elapsed(),
        };
        if let Some(why) = w.done() {
            println!("reforged: Load Game: loading done ({why}, {} ms)", l.since.elapsed().as_millis());
            self.loading = None;
            self.active = false;
            self.dirty = true;
            return false;
        }
        true
    }

    /// Closes the list on the next tick (Esc, Backspace, a right click),
    /// unless a picked save is already loading.
    pub fn ask_back(&mut self) {
        if self.active && self.loading.is_none() {
            self.back_asked = true;
        }
    }

    /// The save folder, if any.
    pub fn root(&self) -> Option<&Path> {
        self.save_root.as_deref()
    }

    fn open(&mut self, shelf: bool) {
        self.entries = self.save_root.as_deref().map(|r| scan(r, shelf)).unwrap_or_default();
        self.cursor = 0;
        self.top = 0;
        // Buttons already down (the Cross that chose Load Game) count only
        // once let go.
        self.held = 0xffff;
        self.next = None;
        self.active = true;
        self.dirty = true;
        println!("reforged: Load Game: {} saves", self.entries.len());
    }

    fn scroll(&mut self, d: i32) {
        let max = self.entries.len().saturating_sub(ROWS) as i32;
        self.top = (self.top as i32 + d).clamp(0, max) as usize;
        self.cursor = self.cursor.clamp(self.top, self.top + ROWS - 1).min(self.entries.len().saturating_sub(1));
        self.dirty = true;
    }

    fn scroll_to_cursor(&mut self) {
        if self.cursor < self.top {
            self.top = self.cursor;
        } else if self.cursor >= self.top + ROWS {
            self.top = self.cursor + 1 - ROWS;
        }
    }

    fn hit(&self, p: (f32, f32)) -> Option<Hit> {
        let [x, y, w, h] = PANEL;
        if p.0 < x || p.0 > x + w || p.1 < y || p.1 > y + h {
            return None;
        }
        let [kx, ky, kw, kh] = BACK_BOX;
        if p.0 >= kx && p.0 <= kx + kw && p.1 >= ky && p.1 <= ky + kh {
            return Some(Hit::Back);
        }
        let (ux, uy) = (x + w - 0.035, LIST_Y - 0.012);
        if (p.0 - ux).abs() < 0.025 && (p.1 - uy).abs() < 0.02 {
            return Some(Hit::Up);
        }
        let dy = LIST_Y + ROW_H * ROWS as f32 + 0.012;
        if (p.0 - ux).abs() < 0.025 && (p.1 - dy).abs() < 0.02 {
            return Some(Hit::Down);
        }
        let r = ((p.1 - LIST_Y) / ROW_H).floor();
        if r < 0.0 || r >= ROWS as f32 {
            return None;
        }
        let i = self.top + r as usize;
        (i < self.entries.len()).then_some(Hit::Row(i))
    }

    /// A new canvas when the list changed, over `pic` (the game's 4:3
    /// menu area in window pixels): (canvas, x, y). `None`: unchanged.
    pub fn paint(&mut self, w: u32, h: u32, pic: [f32; 4]) -> Option<(Canvas, u32, u32)> {
        let key = (w, h, pic.map(|v| v as i32));
        if !self.dirty && self.painted == Some(key) {
            return None;
        }
        self.dirty = false;
        self.painted = Some(key);
        let [px, py, pw, ph] = pic;
        let (x0, y0) = (px.max(0.0), py.max(0.0));
        let mut c = Canvas::new(pw.max(1.0).ceil() as u32, ph.max(1.0).ceil() as u32);
        if !self.active {
            return Some((c, x0 as u32, y0 as u32));
        }
        let f = &self.fonts;
        let sx = |v: f32| v * pw;
        let sy = |v: f32| v * ph;
        // The panel: dark glass over the title.
        let [bx, by, bw, bh] = PANEL;
        c.rrect(sx(bx), sy(by), sx(bw), sy(bh), sy(0.012), [0.05, 0.035, 0.025, 0.88]);
        c.rrect_line(sx(bx), sy(by), sx(bw), sy(bh), sy(0.012), (ph * 0.002).max(1.0), [GOLD[0], GOLD[1], GOLD[2], 0.55]);
        let text = |c: &mut Canvas, face: Face, size: f32, x: f32, y: f32, t: &str, col: Rgba| {
            let o = (size * 0.05).max(1.0);
            c.text(f, face, size, x + o, y + o, t, SHADOW);
            c.text(f, face, size, x, y, t, col);
        };
        text(&mut c, Face::Cinzel, sy(0.05), sx(bx + 0.03), sy(HEAD_Y), "Load Game", INK);
        if self.entries.is_empty() {
            text(&mut c, Face::Belleza, sy(0.032), sx(bx + 0.03), sy(LIST_Y + 0.08), "No saves yet.", SOFT);
            text(&mut c, Face::Belleza, sy(0.026), sx(bx + 0.03), sy(LIST_Y + 0.13), "The game saves by itself after each mission; F5 makes a quick save.", FAINT);
        }
        let loading = self.loading.as_ref().map(|l| l.dots);
        for r in 0..ROWS {
            let i = self.top + r;
            let Some(e) = self.entries.get(i) else { break };
            let lit = i == self.cursor;
            let ry = LIST_Y + ROW_H * r as f32;
            let (rx, rw, rh) = (bx + 0.02, bw - 0.08, ROW_H - 0.012);
            if lit && loading.is_some() {
                // Chosen: a stronger fill and a thicker gold frame.
                c.rrect(sx(rx), sy(ry), sx(rw), sy(rh), sy(0.008), [0.62, 0.45, 0.18, 0.55]);
                c.rrect_line(sx(rx), sy(ry), sx(rw), sy(rh), sy(0.008), (ph * 0.004).max(2.0), GOLD);
            } else if lit {
                c.rrect(sx(rx), sy(ry), sx(rw), sy(rh), sy(0.008), [0.55, 0.40, 0.18, 0.35]);
                c.rrect_line(sx(rx), sy(ry), sx(rw), sy(rh), sy(0.008), (ph * 0.002).max(1.0), [GOLD[0], GOLD[1], GOLD[2], 0.9]);
            } else {
                c.rrect(sx(rx), sy(ry), sx(rw), sy(rh), sy(0.008), [1.0, 1.0, 1.0, 0.04]);
            }
            // The picture, 16:9 in the row's height.
            let th = sy(rh - 0.016);
            let tw = th * 16.0 / 9.0;
            let (tx, ty) = (sx(rx + 0.008), sy(ry + 0.008));
            match &e.thumb {
                Some(t) => {
                    let px = &t.0;
                    c.rect_with(tx, ty, tw, th, |u, v| {
                        let x = ((u * THUMB_W as f32) as u32).min(THUMB_W - 1);
                        let y = ((v * THUMB_H as f32) as u32).min(THUMB_H - 1);
                        let o = ((y * THUMB_W + x) * 4) as usize;
                        [px[o] as f32 / 255.0, px[o + 1] as f32 / 255.0, px[o + 2] as f32 / 255.0, 1.0]
                    });
                }
                None => {
                    c.rect(tx, ty, tw, th, [0.12, 0.09, 0.07, 1.0]);
                    c.text_centred(f, Face::Cinzel, th * 0.22, tx + tw / 2.0, ty + th * 0.58, "SoR", FAINT);
                }
            }
            c.frame(tx, ty, tw, th, 1.0, [0.0, 0.0, 0.0, 0.6]);
            // The words.
            let wx = tx + tw + sx(0.02);
            let title_size = sy(0.036);
            text(&mut c, Face::Cinzel, title_size, wx, ty + sy(0.032), &e.title, if lit { INK } else { SOFT });
            if let Some(t) = e.time {
                c.text_right(f, Face::Belleza, sy(0.026), sx(rx + rw - 0.015), ty + sy(0.03), &local_time(t), FAINT);
            }
            let place = if e.place.is_empty() { "" } else { e.place.as_str() };
            text(&mut c, Face::Belleza, sy(0.03), wx, ty + sy(0.072), place, SOFT);
            let mut line = Vec::new();
            if !e.level.is_empty() {
                line.push(e.level.clone());
            }
            if let Some(s) = e.play_secs {
                line.push(format!("Play time {}", play_time(s)));
            }
            if matches!(e.source, Source::Snapshot(_)) {
                line.push("Exactly where you left".into());
            }
            if matches!(e.source, Source::Shelf(_)) {
                line.push("On the shelf".into());
            }
            text(&mut c, Face::Belleza, sy(0.026), wx, ty + sy(0.11), &line.join("  ·  "), FAINT);
            if lit && loading.is_some() {
                c.text_right(f, Face::Cinzel, sy(0.034), sx(rx + rw - 0.015), ty + sy(0.105), "Loading", GOLD);
            }
            if loading.is_some() && !lit {
                // Dim the others.
                c.rrect(sx(rx), sy(ry), sx(rw), sy(rh), sy(0.008), [0.02, 0.015, 0.01, 0.6]);
            }
        }
        // Scroll arrows.
        let ax = bx + bw - 0.035;
        if self.top > 0 {
            c.triangle((sx(ax - 0.015), sy(LIST_Y - 0.002)), (sx(ax + 0.015), sy(LIST_Y - 0.002)), (sx(ax), sy(LIST_Y - 0.025)), GOLD);
        }
        if self.top + ROWS < self.entries.len() {
            let dy = LIST_Y + ROW_H * ROWS as f32;
            c.triangle((sx(ax - 0.015), sy(dy + 0.002)), (sx(ax + 0.015), sy(dy + 0.002)), (sx(ax), sy(dy + 0.025)), GOLD);
        }
        if let Some(d) = loading {
            let t = format!("Loading save{}", ".".repeat(d as usize));
            text(&mut c, Face::Belleza, sy(0.028), sx(bx + 0.03), sy(FOOT_Y), &t, GOLD);
        } else {
            // Back: a button for the mouse (Esc, Backspace, Circle,
            // Triangle and a right click do the same).
            let [kx, ky, kw, kh] = BACK_BOX;
            let (fill, edge, ink) = if self.back_hot {
                ([0.55, 0.40, 0.18, 0.45], [GOLD[0], GOLD[1], GOLD[2], 1.0], INK)
            } else {
                ([1.0, 1.0, 1.0, 0.06], [GOLD[0], GOLD[1], GOLD[2], 0.6], SOFT)
            };
            c.rrect(sx(kx), sy(ky), sx(kw), sy(kh), sy(0.01), fill);
            c.rrect_line(sx(kx), sy(ky), sx(kw), sy(kh), sy(0.01), (ph * 0.002).max(1.0), edge);
            c.triangle((sx(kx + 0.022), sy(ky + kh * 0.5)), (sx(kx + 0.042), sy(ky + kh * 0.25)), (sx(kx + 0.042), sy(ky + kh * 0.75)), edge);
            text(&mut c, Face::Belleza, sy(0.03), sx(kx + 0.058), sy(FOOT_Y), "Back", ink);
            c.text_right(f, Face::Belleza, sy(0.026), sx(bx + bw - 0.03), sy(FOOT_Y), "Esc  Back     Enter / click  Load", FAINT);
        }
        Some((c, x0 as u32, y0 as u32))
    }
}

/// What the wait after a pick looks at, each tick.
struct Wait {
    load_error: bool,
    list_again: bool,
    title_gone: bool,
    shown: bool,
    title_after_load: u32,
    elapsed: Duration,
}

impl Wait {
    /// Why the wait is over, if it is.
    fn done(&self) -> Option<&'static str> {
        if self.load_error {
            Some("the game has a message about the save")
        } else if self.list_again {
            Some("back at the list")
        } else if self.title_gone && self.shown {
            Some("in the game")
        } else if self.title_after_load >= TITLE_AFTER_LOAD_TICKS {
            Some("the title stayed after the load")
        } else if self.elapsed > LOADING_MAX {
            Some("waited too long")
        } else {
            None
        }
    }
}

enum Hit {
    Row(usize),
    Up,
    Down,
    Back,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loading_wait_ends_only_when_the_game_is_in() {
        let w = |title_gone, shown| Wait { load_error: false, list_again: false, title_gone, shown, title_after_load: 0, elapsed: Duration::from_secs(1) };
        // Title still up, or gone behind a black screen: keep waiting.
        assert_eq!(w(false, true).done(), None);
        assert_eq!(w(true, false).done(), None);
        assert_eq!(w(true, true).done(), Some("in the game"));
        let err = Wait { load_error: true, ..w(false, false) };
        assert!(err.done().is_some());
        let stuck = Wait { title_after_load: TITLE_AFTER_LOAD_TICKS, ..w(false, true) };
        assert!(stuck.done().is_some());
        let long = Wait { elapsed: LOADING_MAX + Duration::from_secs(1), ..w(false, false) };
        assert!(long.done().is_some());
    }

    /// `SOR_LOAD_SHOTS=DIR`: the list as shown, and once a save is picked
    /// (lit, "Loading"), as PNGs over a grey backdrop.
    #[test]
    fn loading_shots() {
        let Some(dir) = std::env::var_os("SOR_LOAD_SHOTS").map(PathBuf::from) else { return };
        std::fs::create_dir_all(&dir).unwrap();
        let mut b = SaveBrowser::new(None);
        let thumb = Thumb((0..THUMB_W * THUMB_H).flat_map(|i| [(i % THUMB_W) as u8 / 2 + 60, 90, 70, 255]).collect());
        b.entries = (0..5)
            .map(|i| Entry {
                source: Source::Card(i),
                title: format!("Save {}", i + 1),
                place: "Colosseum".into(),
                level: "Normal".into(),
                play_secs: Some(3600 + u32::from(i) * 600),
                time: Some(1_797_600_000 - u64::from(i) * 86_400),
                thumb: Some(thumb.clone()),
            })
            .collect();
        b.active = true;
        b.cursor = 1;
        let (w, h) = (1280u32, 960u32);
        let shot = |b: &mut SaveBrowser, name: &str| {
            b.dirty = true;
            let (c, _, _) = b.paint(w, h, [0.0, 0.0, w as f32, h as f32]).unwrap();
            let px = c.straight();
            let mut out = vec![0u8; px.len()];
            for (o, p) in out.chunks_mut(4).zip(px.chunks(4)) {
                let a = f32::from(p[3]) / 255.0;
                for i in 0..3 {
                    o[i] = (f32::from(p[i]) * a + 70.0 * (1.0 - a)) as u8;
                }
                o[3] = 255;
            }
            let f = std::fs::File::create(dir.join(name)).unwrap();
            let mut enc = png::Encoder::new(std::io::BufWriter::new(f), c.w, c.h);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            enc.write_header().unwrap().write_image_data(&out).unwrap();
        };
        shot(&mut b, "list.png");
        b.back_hot = true;
        shot(&mut b, "list-back-hover.png");
        b.back_hot = false;
        b.loading = Some(Loading { since: Instant::now(), title_frames: 0, title_still: 0, title_after_load: 0, dots: 3 });
        shot(&mut b, "loading.png");
    }

    #[test]
    fn dates() {
        assert_eq!(civil(0), (1970, 1, 1));
        assert_eq!(civil(20_434), (2025, 12, 12));
        assert_eq!(play_time(3725), "1:02:05");
    }

    #[test]
    fn thumbs_scale_and_round_trip() {
        let (w, h) = (640u32, 480u32);
        let px: Vec<u8> = (0..w * h).flat_map(|i| [(i % 256) as u8, 50, 200, 255]).collect();
        let t = Thumb::from_frame(w, h, &px).unwrap();
        assert_eq!(t.0.len(), (THUMB_W * THUMB_H * 4) as usize);
        let dir = std::env::temp_dir().join(format!("sor-thumb-{}", std::process::id()));
        let p = dir.join("t.png");
        t.write(&p).unwrap();
        let back = Thumb::read(&p).unwrap();
        assert!(back.0 == t.0);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn scans_card_and_info() {
        let dir = std::env::temp_dir().join(format!("sor-browse-{}", std::process::id()));
        let card = dir.join("card1").join(pcsave::CARD_FILE);
        std::fs::create_dir_all(card.parent().unwrap()).unwrap();
        let mut b = vec![0u8; 52_516];
        // File 3 used: Hard, one hour.
        let at = 0xcb24 + 2 * 48;
        b[at] = 1;
        b[at + 1] = 1;
        b[at + 8..at + 12].copy_from_slice(&(3600u32 * 60).to_le_bytes());
        std::fs::write(&card, &b).unwrap();
        let e = scan(&dir, true);
        assert_eq!(e.len(), 1);
        assert_eq!(e[0].source, Source::Card(2));
        assert_eq!(e[0].level, "Hard");
        assert_eq!(e[0].play_secs, Some(3600));
        pcsave::write_info(&dir, &pcsave::SaveInfo { file: 2, time: 100, level: "Nightmare".into(), place: "Colosseum".into(), play_frames: 1 }).unwrap();
        let e = scan(&dir, true);
        assert_eq!((e[0].level.as_str(), e[0].place.as_str(), e[0].time), ("Nightmare", "Colosseum", Some(100)));
        std::fs::remove_dir_all(&dir).ok();
    }
}
