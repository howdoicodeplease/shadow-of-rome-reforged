//! The travel map's picture (`travel_menu`), painted on a worker thread
//! (`SOR_OVERLAY_THREAD=0`: on the main thread) and only where it changed.
//!
//! The game runs on under the map while it travels ("Travelling to ..."),
//! and the main loop runs the game's ticks. The whole map at 4K is 2400 x
//! 1940 pixels: painting and uploading all of it for every step of the
//! glow held that loop up 20 times a second, and every third game frame
//! came late. Now the whole map is painted when it opens; after that only
//! the lit building under the cursor (the glow), the labels when the
//! cursor moves, and the footer when its words change.

use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc};

use sor_machine::pcboot::Language;

use crate::travel_art::{Art, Spr, H, LIT, W};
use crate::travel_menu::{GOLD, INK, RULE, SHADOW, SOFT};
use crate::ui::{Canvas, Face, Fonts, Rgba};

/// The map's lit buildings: offered places dimmed (the map's own
/// 0x60/0x80), the one under the cursor glowing.
const DIM: f32 = 0.75;
/// The whole map is handed over in strips this high.
const STRIP: u32 = 128;

/// Where the map is in the window: 4:3 as the game draws it, as large as
/// fits above a footer line, centred (the scene shows dimmed at the sides,
/// so the screen stays 16:9).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Geom {
    /// Top-left corner in the window, and the canvas (map and footer).
    pub x0: u32,
    pub y0: u32,
    pub cw: u32,
    pub ch: u32,
    /// The map without the footer, and the footer's height.
    pw: f32,
    ph: f32,
    foot: f32,
    /// Layout units to pixels.
    pub sx: f32,
    pub sy: f32,
}

impl Geom {
    pub fn new(w: u32, h: u32) -> Geom {
        let (ww, wh) = (w as f32, h as f32);
        let foot = (wh * 0.065).max(22.0);
        let ph = (wh * 0.9 - foot).min(ww * 0.94 * 3.0 / 4.0).max(120.0);
        let pw = ph * 4.0 / 3.0;
        let (cw, ch) = (pw.ceil() as u32, (ph + foot).ceil() as u32);
        Geom {
            x0: ((ww - cw as f32) / 2.0).max(0.0) as u32,
            y0: ((wh - ch as f32) / 2.0).max(0.0) as u32,
            cw,
            ch,
            pw,
            ph,
            foot,
            sx: pw / W,
            sy: ph / H,
        }
    }

    fn at(&self, s: &Spr) -> [f32; 4] {
        [s.x * self.sx, s.y * self.sy, s.w * self.sx, s.h * self.sy]
    }

    /// The pixels `r` (x, y, w, h) touches: x, y, w, h.
    fn area(&self, r: [f32; 4]) -> [u32; 4] {
        let clip = |v: f32, max: u32| (v.max(0.0) as u32).min(max);
        let (x0, y0) = (clip((r[0] - 1.0).floor(), self.cw), clip((r[1] - 1.0).floor(), self.ch));
        let (x1, y1) = (clip((r[0] + r[2] + 1.0).ceil(), self.cw), clip((r[1] + r[3] + 1.0).ceil(), self.ch));
        [x0, y0, x1.saturating_sub(x0), y1.saturating_sub(y0)]
    }
}

/// The footer: the buttons (travel, stay), or the trip under way.
#[derive(Debug, Clone, PartialEq)]
pub enum Foot {
    Hints(String, String),
    Trip(String),
}

/// Everything the map shows.
#[derive(Debug, Clone, PartialEq)]
pub struct Look {
    /// A new one paints the whole map.
    pub gen: u64,
    pub geom: Geom,
    /// The offered places, by the map's place number.
    pub places: Vec<u16>,
    pub here: Option<u16>,
    pub cursor: (u16, String),
    /// The glow under the cursor, 0..1.
    pub glow: f32,
    pub foot: Foot,
    /// The place names redrawn sharp (`Display::crisp_text`).
    pub crisp: bool,
}

/// A painted part of the map: where on its canvas (x, y, w, h) and the
/// premultiplied RGBA8 pixels.
pub struct Patch {
    pub geom: Geom,
    pub rect: [u32; 4],
    pub bytes: Vec<u8>,
    /// A strip of the whole map (they come top down), and its last one.
    pub whole: bool,
    pub last: bool,
}

/// The worker's answer to one [`Look`].
pub struct Done {
    pub gen: u64,
    pub art: Result<Arc<Art>, String>,
    pub patches: Vec<Patch>,
}

struct Painter {
    fonts: Fonts,
    dir: PathBuf,
    language: Language,
    art: Option<Result<Arc<Art>, String>>,
    /// The map with the offered places dimly lit, for the canvas size and
    /// the places it was painted for.
    base: Option<(u32, u32, Vec<u16>, Canvas)>,
    /// What the last patches brought the picture to.
    last: Option<Look>,
}

impl Painter {
    fn new(dir: PathBuf, language: Language) -> Painter {
        Painter { fonts: Fonts::new(), dir, language, art: None, base: None, last: None }
    }

    /// The parts of the map that differ from the last look.
    fn paint(&mut self, look: Look) -> Done {
        let (dir, language) = (&self.dir, self.language);
        let art = self.art.get_or_insert_with(|| crate::travel_art::load(Path::new(dir), language).map(Arc::new)).clone();
        let gen = look.gen;
        let patches = match &art {
            Ok(art) => self.patches(art, &look),
            Err(_) => Vec::new(),
        };
        self.last = Some(look);
        Done { gen, art, patches }
    }

    fn patches(&mut self, art: &Art, look: &Look) -> Vec<Patch> {
        let g = look.geom;
        if !matches!(&self.base, Some((w, h, p, _)) if (*w, *h) == (g.cw, g.ch) && *p == look.places) {
            self.base = Some((g.cw, g.ch, look.places.clone(), paint_base(art, &g, &look.places)));
        }
        let Some((_, _, _, base)) = &self.base else { return Vec::new() };
        let patch = |rect: [u32; 4], bytes, whole, last| Patch { geom: g, rect, bytes, whole, last };
        let old = self.last.as_ref().filter(|l| l.gen == look.gen && l.geom == g && l.places == look.places && l.here == look.here);
        let Some(old) = old else {
            let bytes = compose(&self.fonts, art, base, look, [0, 0, g.cw, g.ch]).bytes();
            let row = g.cw as usize * 4;
            let n = bytes.len().div_ceil(row * STRIP as usize);
            return bytes
                .chunks(row * STRIP as usize)
                .enumerate()
                .map(|(i, b)| patch([0, i as u32 * STRIP, g.cw, (b.len() / row) as u32], b.to_vec(), true, i + 1 == n))
                .collect();
        };
        let mut areas = Vec::new();
        if old.cursor != look.cursor {
            for l in [old, look] {
                areas.extend(lit(art, l.cursor.0).map(|s| g.area(g.at(s))));
                areas.extend(label_areas(&self.fonts, art, l));
            }
        } else if old.glow != look.glow {
            areas.extend(lit(art, look.cursor.0).map(|s| g.area(g.at(s))));
        }
        if old.foot != look.foot {
            areas.push(g.area([0.0, g.ph, g.pw, g.foot]));
        }
        areas.retain(|a| a[2] > 0 && a[3] > 0);
        areas.into_iter().map(|a| patch(a, compose(&self.fonts, art, base, look, a).bytes(), false, false)).collect()
    }
}

/// Place `no`'s lit building.
fn lit(art: &Art, no: u16) -> Option<&Spr> {
    art.lits.get(usize::from(no)).filter(|_| usize::from(no) < LIT)
}

fn src(s: &Spr) -> [f32; 4] {
    [s.u, s.v, s.w, s.h]
}

fn paint_base(art: &Art, g: &Geom, places: &[u16]) -> Canvas {
    let mut b = Canvas::new(g.cw, g.ch);
    b.image_part(&art.map.px, art.map.w, art.map.h, src(&art.bare), g.at(&art.bare), [1.0; 4]);
    for s in places.iter().filter_map(|&no| lit(art, no)) {
        b.image_part(&art.lit.px, art.lit.w, art.lit.h, src(s), g.at(s), [DIM, DIM, DIM, 1.0]);
    }
    b
}

/// The plate for a place whose label the map lacks: x, y, w, h and the
/// text size.
fn plate(f: &Fonts, g: &Geom, name: &str) -> ([f32; 4], f32) {
    let size = g.ph * 0.045;
    let tw = Canvas::measure(f, Face::Cinzel, size, name);
    ([(g.pw - tw) / 2.0 - size, g.ph * 0.84, tw + size * 2.0, size * 1.6], size)
}

/// What the cursor's label covers.
fn label_areas(f: &Fonts, art: &Art, look: &Look) -> Vec<[u32; 4]> {
    let g = &look.geom;
    match art.names.get(usize::from(look.cursor.0)).filter(|l| !l.is_empty()) {
        Some(l) => l.iter().map(|s| g.area(g.at(s))).collect(),
        None => vec![g.area(plate(f, g, &look.cursor.1).0)],
    }
}

/// The pixels `area` (x, y, w, h) of the finished map.
fn compose(f: &Fonts, art: &Art, base: &Canvas, look: &Look, area: [u32; 4]) -> Canvas {
    let g = &look.geom;
    let mut c = base.part(area);
    // Everything is placed on the whole map, then moved so that `area`
    // starts at 0, 0; the canvas cuts off the rest.
    let (ox, oy) = (area[0] as f32, area[1] as f32);
    let at = |s: &Spr| {
        let [x, y, w, h] = g.at(s);
        [x - ox, y - oy, w, h]
    };
    if let Some(s) = lit(art, look.cursor.0) {
        let k = look.glow;
        c.image_part(&art.lit.px, art.lit.w, art.lit.h, src(s), at(s), [k * 1.3, k * 1.2, k * 1.05, k]);
    }
    match art.names.get(usize::from(look.cursor.0)).filter(|l| !l.is_empty()) {
        Some(l) => {
            for s in l {
                match art.crisp_label(s).filter(|_| look.crisp) {
                    Some(p) => c.image_part(&p.px, p.w, p.h, [0.0, 0.0, p.w as f32, p.h as f32], at(s), [1.0; 4]),
                    None => c.image_part(&art.labels.px, art.labels.w, art.labels.h, src(s), at(s), [1.0; 4]),
                }
            }
        }
        None => {
            // No label of its own: its name on a plate near the bottom.
            let ([bx, by, bw, bh], size) = plate(f, g, &look.cursor.1);
            let (bx, by) = (bx - ox, by - oy);
            c.rrect(bx, by, bw, bh, bh * 0.2, [0.06, 0.045, 0.03, 0.85]);
            c.rrect_line(bx, by, bw, bh, bh * 0.2, (g.ph * 0.003).max(1.0), RULE);
            c.text_centred(f, Face::Cinzel, size, g.pw / 2.0 - ox, by + bh * 0.5 + size * 0.36, &look.cursor.1, INK);
        }
    }
    // "You are here" under the building of the place the player is in.
    if let Some(s) = look.here.and_then(|no| lit(art, no)) {
        let size = (g.ph * 0.03).max(11.0);
        let text = "You are here";
        let tw = Canvas::measure(f, Face::Belleza, size, text);
        let cx = (s.x + s.w / 2.0) * g.sx;
        let top = ((s.y + s.h) * g.sy + size * 0.2).min(g.ph - size * 2.0) - oy;
        let (bw, bh) = (tw + size * 1.2, size * 1.5);
        let bx = (cx - bw / 2.0).clamp(0.0, g.pw - bw) - ox;
        let cx = cx - ox;
        let pin = size * 0.35;
        c.triangle((cx - pin, top + pin), (cx + pin, top + pin), (cx, top), GOLD);
        c.rrect(bx, top + pin, bw, bh, bh * 0.25, [0.06, 0.045, 0.03, 0.88]);
        c.rrect_line(bx, top + pin, bw, bh, bh * 0.25, (g.ph * 0.0025).max(1.0), GOLD);
        c.text_centred(f, Face::Belleza, size, bx + bw / 2.0, top + pin + bh * 0.5 + size * 0.34, text, GOLD);
    }
    // Footer: the buttons, or the trip under way.
    let fs = (g.foot * 0.42).max(12.0);
    let line = g.ph + g.foot * 0.62 - oy;
    let shadowed = |c: &mut Canvas, x: f32, t: &str, col: Rgba, side: i32| {
        let o = (fs * 0.07).max(1.0);
        for (d, cc) in [(o, SHADOW), (0.0, col)] {
            let (x, y) = (x - ox + d, line + d);
            match side {
                -1 => {
                    c.text(f, Face::Belleza, fs, x, y, t, cc);
                }
                0 => c.text_centred(f, Face::Belleza, fs, x, y, t, cc),
                _ => c.text_right(f, Face::Belleza, fs, x, y, t, cc),
            }
        }
    };
    match &look.foot {
        Foot::Trip(t) => shadowed(&mut c, g.pw / 2.0, t, GOLD, 0),
        Foot::Hints(travel, stay) => {
            shadowed(&mut c, g.pw * 0.03, stay, SOFT, -1);
            shadowed(&mut c, g.pw * 0.97, travel, SOFT, 1);
        }
    }
    c
}

/// The painter and the thread it runs on; one look at a time.
pub struct Worker {
    how: How,
    busy: bool,
}

enum How {
    Thread { tx: mpsc::Sender<Look>, rx: mpsc::Receiver<Done>, dir: PathBuf, language: Language },
    /// No thread: painted as soon as asked for.
    Here { painter: Box<Painter>, done: Option<Done> },
}

impl Worker {
    /// `dir`: the installed game's data folder.
    pub fn new(dir: PathBuf, language: Language) -> Worker {
        let how = Self::thread(&dir, language).unwrap_or_else(|| Self::here(dir, language));
        Worker { how, busy: false }
    }

    fn here(dir: PathBuf, language: Language) -> How {
        How::Here { painter: Box::new(Painter::new(dir, language)), done: None }
    }

    fn thread(dir: &Path, language: Language) -> Option<How> {
        if !crate::overlay_paint::on() {
            return None;
        }
        let (tx, looks) = mpsc::channel::<Look>();
        let (done, rx) = mpsc::channel();
        let from = dir.to_path_buf();
        std::thread::Builder::new()
            .name("travel map".into())
            .spawn(move || {
                let mut p = Painter::new(from, language);
                for look in looks {
                    if done.send(p.paint(look)).is_err() {
                        break;
                    }
                }
            })
            .ok()?;
        Some(How::Thread { tx, rx, dir: dir.to_path_buf(), language })
    }

    /// A look is being painted: ask for the next one when it is done.
    pub fn busy(&self) -> bool {
        self.busy
    }

    pub fn ask(&mut self, look: Look) {
        self.busy = true;
        let lost = match &mut self.how {
            How::Thread { tx, dir, language, .. } => match tx.send(look) {
                Ok(()) => return,
                Err(mpsc::SendError(look)) => Some((std::mem::take(dir), *language, look)),
            },
            How::Here { painter, done } => {
                *done = Some(painter.paint(look));
                None
            }
        };
        if let Some((dir, language, look)) = lost {
            eprintln!("reforged: travel map: the worker stopped; painting on the main thread");
            self.how = Self::here(dir, language);
            self.ask(look);
        }
    }

    /// What is painted by now.
    pub fn take(&mut self) -> Option<Done> {
        let done = match &mut self.how {
            How::Thread { rx, .. } => match rx.try_recv() {
                Ok(d) => Some(d),
                Err(mpsc::TryRecvError::Empty) => None,
                Err(mpsc::TryRecvError::Disconnected) => {
                    // The next look finds it gone and is painted here.
                    self.busy = false;
                    None
                }
            },
            How::Here { done, .. } => done.take(),
        };
        if done.is_some() {
            self.busy = false;
        }
        done
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A made-up map: a gradient, two buildings side by side, a label over
    /// the first one, none for the second.
    fn art() -> Art {
        let sheet = |w: u32, h: u32, f: &dyn Fn(u32, u32) -> [f32; 4]| crate::travel_art::Sheet { w, h, px: (0..w * h).map(|i| f(i % w, i / w)).collect() };
        let spr = |u: f32, v: f32, x: f32, y: f32, w: f32, h: f32| Spr { u, v, x, y, w, h };
        let mut names = vec![Vec::new(); LIT];
        names[0] = vec![spr(0.0, 0.0, 90.0, 130.0, 144.0, 56.0)];
        let mut lits = vec![spr(0.0, 0.0, 0.0, 0.0, 0.0, 0.0); LIT];
        lits[0] = spr(0.0, 0.0, 100.0, 100.0, 56.0, 56.0);
        lits[1] = spr(56.0, 0.0, 150.0, 110.0, 40.0, 56.0);
        Art {
            map: sheet(512, 512, &|x, y| [x as f32 / 512.0, y as f32 / 512.0, 0.3, 1.0]),
            lit: sheet(256, 64, &|x, y| {
                let a = if (x / 4 + y / 4) % 3 == 0 { 0.0 } else { 0.9 };
                [0.8 * a, 0.5 * a, 0.1 * a, a]
            }),
            labels: sheet(144, 56, &|x, y| [x as f32 / 144.0 * 0.7, y as f32 / 56.0 * 0.7, 0.2, 0.7]),
            crisp: None,
            bare: spr(0.0, 0.0, 0.0, 0.0, 512.0, 448.0),
            lits,
            names,
        }
    }

    /// The map put together from parts is the map painted whole, through
    /// the glow, a cursor move to a place without a label and the trip's
    /// footer (a level of rounding apart at most).
    #[test]
    fn parts_make_the_whole() {
        let mut p = Painter::new(PathBuf::new(), Language::English);
        p.art = Some(Ok(Arc::new(art())));
        for (w, h) in [(1280, 720), (800, 450), (1111, 777)] {
            let g = Geom::new(w, h);
            let look = |cursor: u16, glow: f32, foot: Foot| Look {
                gen: 1,
                geom: g,
                places: vec![0, 1],
                here: Some(1),
                cursor: (cursor, format!("Place {cursor}")),
                glow,
                foot,
                crisp: true,
            };
            let hints = || Foot::Hints("Enter: travel".into(), "Esc: stay here".into());
            let mut shown = vec![0u8; (g.cw * g.ch * 4) as usize];
            let steps = [
                look(0, 0.5, hints()),
                look(0, 0.9, hints()),
                look(1, 0.6, hints()),
                look(1, 0.6, Foot::Trip("Travelling to Place 1.".into())),
                look(1, 0.8, Foot::Trip("Travelling to Place 1..".into())),
                look(0, 0.7, hints()),
            ];
            for (i, l) in steps.into_iter().enumerate() {
                let done = p.paint(l.clone());
                assert!(!done.patches.is_empty());
                assert_eq!(done.patches.iter().any(|p| p.whole), i == 0, "whole only at first");
                for q in &done.patches {
                    let [x, y, w, h] = q.rect;
                    assert!(x + w <= g.cw && y + h <= g.ch);
                    assert_eq!(q.bytes.len(), (w * h * 4) as usize);
                    for (r, row) in q.bytes.chunks((w * 4) as usize).enumerate() {
                        let o = (((y + r as u32) * g.cw + x) * 4) as usize;
                        shown[o..o + row.len()].copy_from_slice(row);
                    }
                }
                let base = &p.base.as_ref().unwrap().3;
                let want = compose(&p.fonts, p.art.as_ref().unwrap().as_ref().unwrap(), base, &l, [0, 0, g.cw, g.ch]).bytes();
                let far = shown.iter().zip(&want).map(|(a, b)| a.abs_diff(*b)).max();
                assert!(far <= Some(1), "{w}x{h} step {i}: {far:?} off");
            }
            p.last = None;
        }
    }

    /// On the GPU (when there is one): the strips and then the parts,
    /// uploaded and drawn as the game does, show the finished map.
    #[test]
    fn parts_land_in_place_on_the_gpu() {
        let Ok((device, queue)) = gpu::open(&Default::default()) else { return };
        let format = gpu::TextureFormat::Rgba8Unorm;
        let (w, h) = (960u32, 540u32);
        let g = Geom::new(w, h);
        let mut p = Painter::new(PathBuf::new(), Language::English);
        p.art = Some(Ok(Arc::new(art())));
        let mut l = Look { gen: 1, geom: g, places: vec![0, 1], here: Some(1), cursor: (0, "A".into()), glow: 0.2, foot: Foot::Trip("Travelling.".into()), crisp: true };
        let mut ui = crate::ui::UiPass::new(&device, format);
        for step in 0..3 {
            for q in p.paint(l.clone()).patches {
                assert_eq!(q.whole, step == 0);
                ui.upload_part(&device, &queue, (g.cw, g.ch), q.rect, &q.bytes, g.x0, g.y0);
            }
            if step == 0 {
                l.glow = 1.0;
            } else {
                l.cursor = (1, "B".into());
                l.foot = Foot::Trip("Travelling...".into());
            }
        }
        p.paint(l.clone()).patches.iter().for_each(|q| ui.upload_part(&device, &queue, (g.cw, g.ch), q.rect, &q.bytes, g.x0, g.y0));
        let size = gpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 };
        let tex = device.create_texture(&gpu::TextureDescriptor {
            label: None,
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: gpu::TextureDimension::D2,
            format,
            usage: gpu::TextureUsages::RENDER_ATTACHMENT | gpu::TextureUsages::COPY_SRC | gpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let row = w * 4;
        queue.write_texture(tex.as_image_copy(), &vec![0; (row * h) as usize], gpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(h) }, size);
        let mut enc = device.create_command_encoder(&Default::default());
        ui.draw(&queue, &mut enc, &tex.create_view(&Default::default()), (w, h), 0.5);
        assert_eq!(row % 256, 0);
        let out = device.create_buffer(&gpu::BufferDescriptor {
            label: None,
            size: u64::from(row * h),
            usage: gpu::BufferUsages::COPY_DST | gpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        enc.copy_texture_to_buffer(
            tex.as_image_copy(),
            gpu::TexelCopyBufferInfo { buffer: &out, layout: gpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(h) } },
            size,
        );
        queue.submit([enc.finish()]);
        out.map_async(gpu::MapMode::Read, .., |_| {});
        let _ = device.poll(gpu::PollType::wait_indefinitely());
        let data = out.slice(..).get_mapped_range().unwrap();
        let base = &p.base.as_ref().unwrap().3;
        let want = compose(&p.fonts, p.art.as_ref().unwrap().as_ref().unwrap(), base, &l, [0, 0, g.cw, g.ch]).bytes();
        for y in 0..g.ch {
            for x in 0..g.cw {
                let (a, b) = ((((y + g.y0) * w + x + g.x0) * 4) as usize, ((y * g.cw + x) * 4) as usize);
                for k in 0..3 {
                    assert!(data[a + k].abs_diff(want[b + k]) <= 2, "pixel {x},{y}: {} not {}", data[a + k], want[b + k]);
                }
            }
        }
    }

    /// Nothing changed: nothing painted. A new generation: all of it.
    #[test]
    fn only_changes_are_painted() {
        let mut p = Painter::new(PathBuf::new(), Language::English);
        p.art = Some(Ok(Arc::new(art())));
        let mut l = Look { gen: 1, geom: Geom::new(640, 480), places: vec![0], here: None, cursor: (0, "A".into()), glow: 0.5, foot: Foot::Trip("t".into()), crisp: true };
        assert!(p.paint(l.clone()).patches.iter().all(|p| p.whole));
        assert!(p.paint(l.clone()).patches.is_empty());
        l.gen = 2;
        let d = p.paint(l);
        assert!(d.patches.last().is_some_and(|p| p.whole && p.last) && d.gen == 2);
        assert_eq!(d.patches.iter().filter(|p| p.last).count(), 1);
    }

    /// Without the game's data the answer says so (the list card shows).
    #[test]
    fn no_art_is_an_answer() {
        let mut w = Worker::new(PathBuf::from("no such folder"), Language::English);
        w.ask(Look { gen: 1, geom: Geom::new(640, 480), places: vec![], here: None, cursor: (0, String::new()), glow: 0.5, foot: Foot::Trip(String::new()), crisp: true });
        let start = std::time::Instant::now();
        loop {
            if let Some(d) = w.take() {
                assert!(d.art.is_err() && d.patches.is_empty() && !w.busy());
                break;
            }
            assert!(start.elapsed().as_secs() < 10);
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }
}
