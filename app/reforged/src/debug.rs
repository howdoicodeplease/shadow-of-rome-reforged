//! Debug tools: level and section select, warp, the draw inspector, pass
//! views, pause / frame step / timescale and cheats.
//!
//! Off by default. Turned on by `enabled = true` in `debug.ini` (beside
//! `display.ini`) or by the `SOR_DEBUG=1` environment variable (the debug
//! launcher sets it). While off nothing here touches the game or the
//! renderer; while on but unused the game runs exactly as it would without
//! (the game-side hook only watches; see `sor_machine::debug`).
//!
//! Keys (only while on):
//! * F2: the debug panel (Tab / Shift+Tab or 1-4 change page; arrows move;
//!   Enter does the row's action). The game gets no keys while it is open.
//! * F3: pause / resume. F4: one frame while paused.
//! * F10: next picture view (normal, colour by pass, wireframe, overdraw).
//! * F12: write this frame's draw list to `debug/draws-FRAME.txt`.
//! * With the panel on its Draws page, a click on the picture lists the
//!   draws under the pointer and selects the topmost (outlined in magenta).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use sor_machine::debug::{self as mdbg, AreaEntry, GameInfo, Place};
use sor_machine::Machine;
use sor_render::debug_draws::{Class, Config, DrawDebug, Report, View};
use winit::keyboard::KeyCode;

use crate::ui::{rgb, Canvas, Face, Fonts, Rgba, UiPass};

const PAGES: [&str; 4] = ["Levels", "Draws", "View", "Game"];
const TIMESCALES: [f32; 7] = [0.1, 0.25, 0.5, 1.0, 2.0, 4.0, 8.0];
const PLAYERS: [Option<u16>; 9] = [None, Some(0), Some(1), Some(2), Some(3), Some(4), Some(5), Some(6), Some(7)];

const BG: Rgba = rgb(0x0b0d12, 0.86);
const TEXT: Rgba = rgb(0xe8e4d8, 1.0);
const DIM: Rgba = rgb(0x9a958a, 1.0);
const GOLD: Rgba = rgb(0xf0c050, 1.0);
const SEL: Rgba = rgb(0x3a5078, 0.9);
const PICK: Rgba = rgb(0x702a70, 0.9);

pub struct DebugTools {
    pub enabled: bool,
    /// The panel is open (it takes the keyboard).
    pub open: bool,
    page: usize,
    dir: PathBuf,
    ctl: Option<mdbg::Handle>,
    pub link: DrawDebug,
    attached: bool,
    paused: bool,
    steps: u32,
    scale: usize,
    acc: f32,
    catalog: Option<Vec<AreaEntry>>,
    info: GameInfo,
    info_at: u64,
    names: BTreeMap<u16, String>,
    learned: BTreeMap<u16, String>,
    learned_dirty: bool,
    sel_area: usize,
    sel_section: usize,
    door: u8,
    player: usize,
    draw_sel: usize,
    view_sel: usize,
    game_sel: usize,
    god: bool,
    one_hit: bool,
    pending_warp: Option<Place>,
    dump_next: bool,
    shift: bool,
    mouse: (f32, f32),
    note: Option<(String, std::time::Instant)>,
    fonts: Fonts,
    ui: Option<UiPass>,
    dirty: bool,
    painted_at: u64,
    shown: bool,
    ticks: u64,
    pick_pending: u8,
}

impl DebugTools {
    /// Reads `debug.ini` in `dir` (written with the defaults when missing).
    pub fn load(dir: &Path) -> DebugTools {
        let path = dir.join("debug.ini");
        let text = std::fs::read_to_string(&path).unwrap_or_else(|_| {
            let t = DEFAULT_INI.to_string();
            let _ = std::fs::write(&path, &t);
            t
        });
        let mut enabled = std::env::var("SOR_DEBUG").is_ok_and(|v| v != "0" && !v.is_empty());
        let mut names = BTreeMap::new();
        let mut section = String::new();
        for line in text.lines() {
            let l = line.split('#').next().unwrap_or("").trim();
            if l.starts_with('[') && l.ends_with(']') {
                section = l[1..l.len() - 1].trim().to_ascii_lowercase();
                continue;
            }
            let Some((k, v)) = l.split_once('=') else { continue };
            let (k, v) = (k.trim(), v.trim());
            match (section.as_str(), k) {
                ("", "enabled") => enabled |= matches!(v, "true" | "1" | "yes" | "on"),
                ("names", _) => {
                    if let Ok(a) = u16::from_str_radix(k, 16) {
                        names.insert(a, v.to_string());
                    }
                }
                _ => {}
            }
        }
        let learned = read_learned(&dir.join("debug").join("learned-names.ini"));
        DebugTools {
            enabled,
            open: false,
            page: 0,
            dir: dir.to_path_buf(),
            ctl: None,
            link: DrawDebug::default(),
            attached: false,
            paused: false,
            steps: 0,
            scale: 3,
            acc: 0.0,
            catalog: None,
            info: GameInfo::default(),
            info_at: 0,
            names,
            learned,
            learned_dirty: false,
            sel_area: 0,
            sel_section: 0,
            door: 0,
            player: 0,
            draw_sel: 0,
            view_sel: 0,
            game_sel: 0,
            god: false,
            one_hit: false,
            pending_warp: None,
            dump_next: false,
            shift: false,
            mouse: (0.0, 0.0),
            note: None,
            fonts: Fonts::new(),
            ui: None,
            dirty: true,
            painted_at: 0,
            shown: false,
            ticks: 0,
            pick_pending: 0,
        }
    }

    fn say(&mut self, s: impl Into<String>) {
        let s = s.into();
        println!("debug: {s}");
        self.note = Some((s, std::time::Instant::now()));
        self.dirty = true;
    }

    fn config(&self) -> std::sync::MutexGuard<'_, Config> {
        self.link.config.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// How many game frames to run for `n` due ones (pause, step, scale).
    pub fn ticks(&mut self, n: u32) -> u32 {
        if !self.enabled {
            return n;
        }
        if self.paused {
            return std::mem::take(&mut self.steps).min(1);
        }
        let k = TIMESCALES[self.scale];
        if k == 1.0 {
            return n;
        }
        self.acc += n as f32 * k;
        let whole = self.acc.floor();
        self.acc -= whole;
        whole as u32
    }

    /// God mode or one-hit kills are on.
    pub fn helps(&self) -> bool {
        self.god || self.one_hit
    }

    /// Before each game frame: installs the hook the first time, places a
    /// warp, and keeps the game's whereabouts for the panel.
    pub fn before_frame(&mut self, m: &mut Machine) {
        if !self.enabled {
            return;
        }
        self.ticks += 1;
        if self.ctl.is_none() {
            self.ctl = Some(mdbg::install(m));
        }
        if self.catalog.is_none() {
            let (areas, _) = mdbg::catalog(m);
            if !areas.is_empty() {
                self.catalog = Some(areas);
                self.dirty = true;
            }
        }
        if let Some(p) = self.pending_warp.take() {
            if mdbg::warp(m, p) {
                self.say(format!("Warping to area {:03X}", p.area));
            } else {
                self.say("Can't warp now (not in an area). Armed it for New Game instead.");
                self.arm_start(p);
            }
        }
        if let Some(c) = &self.ctl {
            if let Ok(mut c) = c.lock() {
                c.god = self.god;
                c.one_hit = self.one_hit;
                for n in c.notes.drain(..) {
                    print!("{n}");
                }
            }
        }
        if self.ticks >= self.info_at {
            self.info_at = self.ticks + 20;
            let i = mdbg::info(m);
            if i != self.info {
                if let Some(name) = &i.chapter_name {
                    if i.area < 0x200 && i.scene >= 0 && !self.learned.contains_key(&i.area) {
                        self.learned.insert(i.area, format!("ch.{} {}", i.chapter, name));
                        self.learned_dirty = true;
                    }
                }
                self.info = i;
                self.dirty = true;
            }
            if self.learned_dirty {
                self.learned_dirty = false;
                write_learned(&self.dir.join("debug").join("learned-names.ini"), &self.learned);
            }
        }
    }

    fn arm_start(&mut self, p: Place) {
        if let Some(c) = &self.ctl {
            if let Ok(mut c) = c.lock() {
                c.start = Some(p);
            }
        }
    }

    /// Once per redraw: attaches the draw inspector to the renderer the
    /// first time (returns the link to attach), and handles a dump.
    pub fn renderer_link(&mut self) -> Option<DrawDebug> {
        if !self.enabled || self.attached {
            return None;
        }
        self.attached = true;
        Some(self.link.clone())
    }

    /// Whether the panel wants the frame's draw list.
    fn want_capture(&self) -> bool {
        (self.open && self.page == 1) || self.dump_next
    }

    fn report(&self) -> Report {
        self.link.report.lock().map(|r| r.clone()).unwrap_or_default()
    }

    /// A key; returns whether it was the debug tools'.
    pub fn key(&mut self, code: KeyCode, pressed: bool, repeat: bool) -> bool {
        if !self.enabled {
            return false;
        }
        if matches!(code, KeyCode::ShiftLeft | KeyCode::ShiftRight) {
            self.shift = pressed;
        }
        match code {
            KeyCode::F2 if pressed && !repeat => {
                self.open = !self.open;
                self.dirty = true;
                self.sync_capture();
                return true;
            }
            KeyCode::F3 if pressed && !repeat => {
                self.paused = !self.paused;
                let s = if self.paused { "Paused (F4 steps one frame)" } else { "Running" };
                self.say(s);
                return true;
            }
            KeyCode::F4 if pressed => {
                if self.paused {
                    self.steps += 1;
                }
                return true;
            }
            KeyCode::F10 if pressed && !repeat => {
                let v = {
                    let mut c = self.config();
                    c.view = match c.view {
                        View::Normal => View::Tint,
                        View::Tint => View::Wire,
                        View::Wire => View::Overdraw,
                        _ => View::Normal,
                    };
                    c.view
                };
                self.say(format!("View: {}", v.name()));
                return true;
            }
            KeyCode::F12 if pressed && !repeat => {
                self.dump_next = true;
                self.sync_capture();
                return true;
            }
            KeyCode::F2 | KeyCode::F3 | KeyCode::F10 | KeyCode::F12 => return true,
            _ => {}
        }
        if !self.open {
            return false;
        }
        if !pressed {
            return true;
        }
        self.dirty = true;
        match code {
            KeyCode::Tab => {
                self.page = if self.shift { (self.page + PAGES.len() - 1) % PAGES.len() } else { (self.page + 1) % PAGES.len() };
                self.sync_capture();
            }
            KeyCode::Digit1 | KeyCode::Digit2 | KeyCode::Digit3 | KeyCode::Digit4 => {
                self.page = match code {
                    KeyCode::Digit1 => 0,
                    KeyCode::Digit2 => 1,
                    KeyCode::Digit3 => 2,
                    _ => 3,
                };
                self.sync_capture();
            }
            KeyCode::Escape => {
                self.open = false;
                self.sync_capture();
            }
            _ => match self.page {
                0 => self.levels_key(code),
                1 => self.draws_key(code),
                2 => self.view_key(code),
                _ => self.game_key(code),
            },
        }
        true
    }

    fn sync_capture(&self) {
        let want = self.want_capture();
        let mut c = self.config();
        c.capture = want;
        if !(self.open && self.page == 1) {
            c.pick = None;
        }
    }

    fn levels_key(&mut self, code: KeyCode) {
        let Some(cat) = self.catalog.clone() else { return };
        let n = cat.len();
        if n == 0 {
            return;
        }
        let step = if self.shift { 10 } else { 1 };
        match code {
            KeyCode::ArrowUp => {
                self.sel_area = (self.sel_area + n - step.min(n)) % n;
                self.sel_section = 0;
            }
            KeyCode::ArrowDown => {
                self.sel_area = (self.sel_area + step) % n;
                self.sel_section = 0;
            }
            KeyCode::PageUp => {
                let st = cat[self.sel_area].stage();
                let to = cat.iter().rposition(|e| e.stage() < st).map(|i| cat.iter().position(|e| e.stage() == cat[i].stage()).unwrap_or(i));
                self.sel_area = to.unwrap_or(0);
                self.sel_section = 0;
            }
            KeyCode::PageDown => {
                let st = cat[self.sel_area].stage();
                self.sel_area = cat.iter().position(|e| e.stage() > st).unwrap_or(self.sel_area);
                self.sel_section = 0;
            }
            KeyCode::ArrowLeft => self.sel_section = self.sel_section.saturating_sub(1),
            KeyCode::ArrowRight => {
                let max = cat[self.sel_area].sections.len().saturating_sub(1);
                self.sel_section = (self.sel_section + 1).min(max);
            }
            KeyCode::BracketLeft => self.door = self.door.saturating_sub(1),
            KeyCode::BracketRight => self.door = self.door.saturating_add(1).min(15),
            KeyCode::KeyP => self.player = (self.player + 1) % PLAYERS.len(),
            KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::KeyS => {
                let e = &cat[self.sel_area];
                let sec = &e.sections[self.sel_section.min(e.sections.len() - 1)];
                let p = Place {
                    area: e.area,
                    door: self.door,
                    scene: Some(sec.scene),
                    player: PLAYERS[self.player],
                    ..Default::default()
                };
                if code == KeyCode::KeyS {
                    let scene = sec.scene;
                    self.arm_start(p);
                    self.say(format!("New Game will start at area {:03X}, scene {}", p.area, scene));
                } else {
                    self.pending_warp = Some(p);
                }
            }
            _ => {}
        }
    }

    fn draws_key(&mut self, code: KeyCode) {
        let r = self.report();
        let n = r.draws.len();
        let step = if self.shift { 20 } else { 1 };
        match code {
            KeyCode::ArrowUp => self.draw_sel = self.draw_sel.saturating_sub(step),
            KeyCode::ArrowDown => self.draw_sel = (self.draw_sel + step).min(n.saturating_sub(1)),
            KeyCode::PageUp => self.draw_sel = self.draw_sel.saturating_sub(30),
            KeyCode::PageDown => self.draw_sel = (self.draw_sel + 30).min(n.saturating_sub(1)),
            KeyCode::Home => self.draw_sel = 0,
            KeyCode::End => self.draw_sel = n.saturating_sub(1),
            KeyCode::KeyH => {
                if let Some(d) = r.draws.get(self.draw_sel) {
                    let mut c = self.config();
                    if !c.hidden.remove(&d.sig) {
                        c.hidden.insert(d.sig);
                    }
                }
            }
            KeyCode::KeyC => {
                let mut c = self.config();
                c.hidden.clear();
                c.selected = None;
                c.pick = None;
            }
            KeyCode::Enter | KeyCode::NumpadEnter => self.dump_next = true,
            _ => {}
        }
        if let Some(d) = r.draws.get(self.draw_sel) {
            self.config().selected = Some(d.sig);
        }
    }

    fn view_rows() -> Vec<View> {
        let mut v = vec![View::Normal, View::Tint, View::Wire, View::Overdraw];
        v.extend(Class::all().into_iter().map(View::Isolate));
        v
    }

    fn view_key(&mut self, code: KeyCode) {
        let views = Self::view_rows();
        let classes = Class::all();
        let rows = views.len() + classes.len();
        match code {
            KeyCode::ArrowUp => self.view_sel = (self.view_sel + rows - 1) % rows,
            KeyCode::ArrowDown => self.view_sel = (self.view_sel + 1) % rows,
            KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Space => {
                let mut c = self.config();
                if self.view_sel < views.len() {
                    c.view = views[self.view_sel];
                } else {
                    c.hidden_classes ^= classes[self.view_sel - views.len()].bit();
                }
            }
            _ => {}
        }
    }

    fn game_key(&mut self, code: KeyCode) {
        const ROWS: usize = 5;
        match code {
            KeyCode::ArrowUp => self.game_sel = (self.game_sel + ROWS - 1) % ROWS,
            KeyCode::ArrowDown => self.game_sel = (self.game_sel + 1) % ROWS,
            KeyCode::ArrowLeft | KeyCode::ArrowRight | KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Space => {
                let right = code != KeyCode::ArrowLeft;
                match self.game_sel {
                    0 => self.paused = !self.paused,
                    1 => self.steps += 1,
                    2 => {
                        self.scale = if right { (self.scale + 1).min(TIMESCALES.len() - 1) } else { self.scale.saturating_sub(1) };
                        self.acc = 0.0;
                    }
                    3 => self.god = !self.god,
                    _ => self.one_hit = !self.one_hit,
                }
            }
            _ => {}
        }
    }

    pub fn mouse_moved(&mut self, x: f32, y: f32) {
        self.mouse = (x, y);
    }

    /// A left click: on the Draws page it picks the draws under the pointer.
    /// `picture` is where the game picture is in the window (x, y, w, h).
    pub fn click(&mut self, picture: [f32; 4]) -> bool {
        if !self.enabled || !self.open {
            return false;
        }
        if self.page != 1 {
            return true;
        }
        let display = self.report().display;
        let (u, v) = ((self.mouse.0 - picture[0]) / picture[2], (self.mouse.1 - picture[1]) / picture[3]);
        if !(0.0..=1.0).contains(&u) || !(0.0..=1.0).contains(&v) || display.0 == 0 {
            return true;
        }
        let p = [u * display.0 as f32, v * display.1 as f32];
        self.config().pick = Some(p);
        self.pick_pending = 2;
        self.dirty = true;
        true
    }

    /// The panel's canvas, painted when something changed, and drawn over
    /// the picture.
    pub fn prepare(&mut self, device: &gpu::Device, queue: &gpu::Queue, format: gpu::TextureFormat, size: (u32, u32), frame: u64) {
        if !self.enabled {
            return;
        }
        if let Some((_, at)) = &self.note {
            if at.elapsed().as_secs() >= 4 {
                self.note = None;
                self.dirty = true;
            }
        }
        // A pick waits for a frame drawn with it, then jumps to the top.
        if self.pick_pending > 0 {
            let r = self.report();
            if !r.picked.is_empty() {
                self.pick_pending -= 1;
                if self.pick_pending == 0 {
                    self.draw_sel = *r.picked.last().unwrap_or(&0);
                    if let Some(d) = r.draws.get(self.draw_sel) {
                        self.config().selected = Some(d.sig);
                    }
                }
            }
        }
        if self.dump_next {
            let r = self.report();
            if !r.draws.is_empty() {
                self.dump_next = false;
                self.sync_capture();
                let path = self.dump(&r);
                self.say(format!("Draw list written to {}", path.display()));
            }
        }
        let live = self.open && self.page == 1;
        let every = if live { 12 } else { 30 };
        if !self.dirty && frame < self.painted_at + every {
            return;
        }
        self.dirty = false;
        self.painted_at = frame;
        let ui = self.ui.get_or_insert_with(|| UiPass::new(device, format));
        let _ = ui;
        let canvas = if self.open { self.paint_panel(size) } else { self.paint_status(size) };
        if let (Some(c), Some(ui)) = (canvas, self.ui.as_mut()) {
            let x = if self.open { size.0.saturating_sub(c.w) } else { 8 };
            ui.upload(device, queue, &c, x, 8);
            self.shown = true;
        } else {
            self.shown = false;
        }
    }

    pub fn draw(&self, queue: &gpu::Queue, enc: &mut gpu::CommandEncoder, view: &gpu::TextureView, size: (u32, u32)) {
        if self.enabled && self.shown {
            if let Some(ui) = &self.ui {
                ui.draw(queue, enc, view, size, 0.0);
            }
        }
    }

    fn status_line(&self) -> String {
        let i = &self.info;
        let v = self.config().view;
        let mut s = format!(
            "DEBUG  area {:03X} door {} scene {}  ch.{}{}",
            i.area,
            i.door,
            i.scene,
            i.chapter,
            i.chapter_name.as_deref().map(|n| format!(" {n}")).unwrap_or_default()
        );
        if self.paused {
            s += "  PAUSED";
        } else if TIMESCALES[self.scale] != 1.0 {
            s += &format!("  x{}", TIMESCALES[self.scale]);
        }
        if v != View::Normal {
            s += &format!("  view: {}", v.name());
        }
        if self.god {
            s += "  god";
        }
        s += "   F2 panel";
        s
    }

    fn paint_status(&self, size: (u32, u32)) -> Option<Canvas> {
        let fs = (size.1 as f32 / 60.0).clamp(12.0, 22.0);
        let line = self.status_line();
        let note = self.note.as_ref().map(|n| n.0.clone());
        let w = Canvas::measure(&self.fonts, Face::Belleza, fs, &line)
            .max(note.as_deref().map_or(0.0, |n| Canvas::measure(&self.fonts, Face::Belleza, fs, n)))
            + fs * 1.5;
        let h = fs * if note.is_some() { 3.0 } else { 1.8 };
        let mut c = Canvas::new(w.min(size.0 as f32) as u32, h as u32);
        c.rect(0.0, 0.0, c.w as f32, c.h as f32, BG);
        c.text(&self.fonts, Face::Belleza, fs, fs * 0.6, fs * 1.25, &line, GOLD);
        if let Some(n) = note {
            c.text(&self.fonts, Face::Belleza, fs, fs * 0.6, fs * 2.5, &n, TEXT);
        }
        Some(c)
    }

    fn paint_panel(&self, size: (u32, u32)) -> Option<Canvas> {
        let w = (size.0 as f32 * 0.52).clamp(420.0, 1100.0).min(size.0 as f32);
        let h = (size.1 as f32 - 16.0).max(200.0);
        let fs = (h / 48.0).clamp(11.0, 20.0);
        let lh = fs * 1.3;
        let mut c = Canvas::new(w as u32, h as u32);
        c.rect(0.0, 0.0, w, h, BG);
        let f = &self.fonts;
        // Tabs.
        let mut x = fs;
        for (i, p) in PAGES.iter().enumerate() {
            let label = format!("{} {}", i + 1, p);
            let tw = Canvas::measure(f, Face::Cinzel, fs, &label);
            if i == self.page {
                c.rect(x - 4.0, 4.0, tw + 8.0, lh + 2.0, SEL);
            }
            c.text(f, Face::Cinzel, fs, x, lh, &label, if i == self.page { GOLD } else { DIM });
            x += tw + fs * 1.5;
        }
        let mut y = lh * 2.4;
        c.text(f, Face::Belleza, fs * 0.95, fs, y, &self.status_line(), GOLD);
        y += lh;
        if let Some((n, _)) = &self.note {
            c.text(f, Face::Belleza, fs * 0.95, fs, y, n, TEXT);
        }
        y += lh * 1.2;
        let rows = ((h - y - lh * 2.0) / lh).max(1.0) as usize;
        let mut ctx = Painter { c: &mut c, f, fs, lh, x: fs, y, w };
        match self.page {
            0 => self.paint_levels(&mut ctx, rows),
            1 => self.paint_draws(&mut ctx, rows),
            2 => self.paint_view(&mut ctx),
            _ => self.paint_game(&mut ctx),
        }
        let help = match self.page {
            0 => "Up/Down area (Shift: x10), PgUp/PgDn stage, Left/Right section, [ ] door, P player, Enter warp, S arm for New Game",
            1 => "Click the picture to pick, Up/Down select (magenta), H hide, C clear, Enter or F12 write list",
            2 => "Up/Down, Enter: pick the view or hide/show a pass. F10 cycles views anywhere",
            _ => "Up/Down, Enter or Left/Right to change. F3 pause, F4 step",
        };
        c.text(f, Face::Belleza, fs * 0.85, fs, h - lh * 0.6, help, DIM);
        Some(c)
    }

    fn area_name(&self, a: u16) -> String {
        self.names.get(&a).or_else(|| self.learned.get(&a)).cloned().unwrap_or_default()
    }

    fn paint_levels(&self, p: &mut Painter<'_>, rows: usize) {
        let Some(cat) = &self.catalog else {
            p.line("Reading the game's area tables...", DIM);
            return;
        };
        let pl = match PLAYERS[self.player] {
            None => "story's".to_string(),
            Some(n) => format!("id {n}"),
        };
        p.line(&format!("Door {}   Player {}   ({} areas, named from debug.ini [names] or learned in play)", self.door, pl, cat.len()), DIM);
        let rows = rows.saturating_sub(6);
        let first = self.sel_area.saturating_sub(rows / 2).min(cat.len().saturating_sub(rows));
        for (i, e) in cat.iter().enumerate().skip(first).take(rows) {
            let here = e.area == self.info.area;
            let t = format!(
                "Stage {:02X}   Area {:03X}   {} section{}   {}{}",
                e.stage(),
                e.area,
                e.sections.len(),
                if e.sections.len() == 1 { "" } else { "s" },
                self.area_name(e.area),
                if here { "   < you are here" } else { "" }
            );
            if i == self.sel_area {
                p.bar(SEL);
            }
            p.line(&t, if i == self.sel_area { GOLD } else { TEXT });
        }
        if let Some(e) = cat.get(self.sel_area) {
            p.gap();
            let mut s = String::from("Sections: ");
            for (j, sec) in e.sections.iter().enumerate() {
                let r = match sec.last {
                    Some(l) if l != sec.scene => format!("{}-{}", sec.scene, l),
                    Some(_) => format!("{}", sec.scene),
                    None => format!("{}+", sec.scene),
                };
                if j == self.sel_section.min(e.sections.len() - 1) {
                    s += &format!("[{}: {}]  ", j + 1, r);
                } else {
                    s += &format!("{}: {}  ", j + 1, r);
                }
            }
            p.line(&s, TEXT);
            let sec = &e.sections[self.sel_section.min(e.sections.len() - 1)];
            p.line(
                &format!("enemy set {}  object set {}  weapon set {}  music {}", sec.em_set, sec.om_set, sec.wp_set, sec.bgm),
                DIM,
            );
        }
    }

    fn paint_draws(&self, p: &mut Painter<'_>, rows: usize) {
        let r = self.report();
        let c = self.config().clone();
        let mut counts = r.counts.clone();
        counts.sort_by_key(|x| std::cmp::Reverse(x.1));
        let mut s = format!("Frame {}  {} draws: ", r.frame, counts.iter().map(|x| x.1).sum::<u32>());
        for (cl, n) in counts.iter().take(8) {
            s += &format!("{} {}  ", cl.name(), n);
        }
        p.line(&s, DIM);
        if !c.hidden.is_empty() {
            p.line(&format!("{} draw(s) hidden (C clears)", c.hidden.len()), GOLD);
        }
        if let Some(pk) = c.pick {
            p.line(&format!("Under the pointer ({:.0}, {:.0}): {} draw(s)", pk[0], pk[1], r.picked.len()), PICK_TEXT);
        }
        if r.draws.is_empty() {
            p.line("(no draws captured yet)", DIM);
            return;
        }
        let rows = rows.saturating_sub(4);
        let sel = self.draw_sel.min(r.draws.len() - 1);
        let first = sel.saturating_sub(rows / 2).min(r.draws.len().saturating_sub(rows));
        for (i, d) in r.draws.iter().enumerate().skip(first).take(rows) {
            let col = d.class.colour();
            p.swatch(rgb(u32::from(col[0]) << 16 | u32::from(col[1]) << 8 | u32::from(col[2]), 1.0));
            if i == sel {
                p.bar(SEL);
            } else if r.picked.contains(&i) {
                p.bar(PICK);
            }
            let hidden = if c.hidden.contains(&d.sig) { "[hidden] " } else { "" };
            p.line(&format!("{hidden}{}", d.line()), if i == sel { GOLD } else { TEXT });
        }
    }

    fn paint_view(&self, p: &mut Painter<'_>) {
        let c = self.config().clone();
        let counts = self.report().counts;
        let views = Self::view_rows();
        p.line("Picture view:", DIM);
        let mut row = 0;
        for v in &views {
            if row == self.view_sel {
                p.bar(SEL);
            }
            let on = c.view == *v;
            if let View::Isolate(cl) = v {
                let col = cl.colour();
                p.swatch(rgb(u32::from(col[0]) << 16 | u32::from(col[1]) << 8 | u32::from(col[2]), 1.0));
            }
            p.line(&format!("{} {}", if on { "(o)" } else { "( )" }, v.name()), if row == self.view_sel { GOLD } else { TEXT });
            row += 1;
        }
        p.gap();
        p.line("Passes drawn (Enter hides/shows):", DIM);
        for cl in Class::all() {
            if row == self.view_sel {
                p.bar(SEL);
            }
            let col = cl.colour();
            p.swatch(rgb(u32::from(col[0]) << 16 | u32::from(col[1]) << 8 | u32::from(col[2]), 1.0));
            let n = counts.iter().find(|x| x.0 == cl).map_or(0, |x| x.1);
            let off = c.hidden_classes & cl.bit() != 0;
            p.line(&format!("{} {}  ({} draws)", if off { "[ ]" } else { "[x]" }, cl.name(), n), if row == self.view_sel { GOLD } else { TEXT });
            row += 1;
        }
    }

    fn paint_game(&self, p: &mut Painter<'_>) {
        let rows = [
            format!("Pause: {}", if self.paused { "on" } else { "off" }),
            "Step one frame".to_string(),
            format!("Speed: x{}", TIMESCALES[self.scale]),
            format!("God mode (no damage): {}", if self.god { "on" } else { "off" }),
            format!("One-hit kills: {}", if self.one_hit { "on" } else { "off" }),
        ];
        for (i, r) in rows.iter().enumerate() {
            if i == self.game_sel {
                p.bar(SEL);
            }
            p.line(r, if i == self.game_sel { GOLD } else { TEXT });
        }
        p.gap();
        let i = &self.info;
        let lines = [
            format!("Area {:03X} (stage {:02X})  door {}  next area {:03X}", i.area, i.area >> 4, i.door, i.next_area),
            format!("Scene {}   mission {}   story {}   fight {}", i.scene, i.mission, i.story, i.fight),
            format!("Chapter {}: {}", i.chapter, i.chapter_name.as_deref().unwrap_or("?")),
            format!("Area kind {}  type {}   difficulty byte {}   game mode {}", i.area_kind, i.area_type, i.difficulty, i.game_id),
            format!("Game time {} frames", i.game_time),
        ];
        for l in lines {
            p.line(&l, DIM);
        }
    }

    fn dump(&self, r: &Report) -> PathBuf {
        let dir = self.dir.join("debug");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join(format!("draws-{:06}.txt", r.frame));
        let mut s = format!(
            "# Shadow of Rome Reforged draw list, frame {}, picture {}x{}\n# area {:03X} scene {} chapter {} {}\n# view {}\n\n",
            r.frame,
            r.display.0,
            r.display.1,
            self.info.area,
            self.info.scene,
            self.info.chapter,
            self.info.chapter_name.as_deref().unwrap_or(""),
            self.config().view.name()
        );
        s += "# draws per pass\n";
        for (c, n) in &r.counts {
            s += &format!("#   {:<24} {n}\n", c.name());
        }
        s += "\n";
        for d in &r.draws {
            s += &d.line();
            s.push('\n');
        }
        let _ = std::fs::write(&path, s);
        path
    }
}

const PICK_TEXT: Rgba = rgb(0xff80ff, 1.0);

struct Painter<'a> {
    c: &'a mut Canvas,
    f: &'a Fonts,
    fs: f32,
    lh: f32,
    x: f32,
    y: f32,
    w: f32,
}

impl Painter<'_> {
    fn line(&mut self, t: &str, col: Rgba) {
        self.c.text(self.f, Face::Belleza, self.fs, self.x + self.fs * 1.1, self.y, t, col);
        self.y += self.lh;
    }
    fn bar(&mut self, col: Rgba) {
        self.c.rect(self.x - 4.0, self.y - self.lh * 0.8, self.w - self.x, self.lh, col);
    }
    fn swatch(&mut self, col: Rgba) {
        let s = self.fs * 0.7;
        self.c.rect(self.x, self.y - s, s, s, col);
    }
    fn gap(&mut self) {
        self.y += self.lh * 0.5;
    }
}

fn read_learned(p: &Path) -> BTreeMap<u16, String> {
    let mut m = BTreeMap::new();
    if let Ok(t) = std::fs::read_to_string(p) {
        for l in t.lines() {
            if let Some((k, v)) = l.split_once('=') {
                if let Ok(a) = u16::from_str_radix(k.trim(), 16) {
                    m.insert(a, v.trim().to_string());
                }
            }
        }
    }
    m
}

fn write_learned(p: &Path, m: &BTreeMap<u16, String>) {
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let mut s = String::from("# Areas seen in play, with the chapter the game was in (written by the debug tools).\n");
    for (a, n) in m {
        s += &format!("{a:03X} = {n}\n");
    }
    let _ = std::fs::write(p, s);
}

const DEFAULT_INI: &str = "# Shadow of Rome Reforged debug tools.
# enabled = true turns them on (F2 panel, F3 pause, F4 step, F10 views,
# F12 draw list). The SOR_DEBUG=1 environment variable does the same.
enabled = false

# Your own names for areas in the level select (area number in hex = name).
# Names the game shows (chapter names) are learned in play into
# debug\\learned-names.ini and used when an area has none here.
[names]
070 = Opening (story start)
";
