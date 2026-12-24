//! Crisp text: redraws the game's font sheet (and, in `words`, the
//! title menu's word pictures) at high resolution.
//!
//! The game draws all menu, message and subtitle text from one font sheet
//! in GS memory: a 512x512 PSMT4 texture of 10x20-texel cells, 51 to a
//! row, holding 142 characters (ASCII, the accented letters for French,
//! German, Spanish and Italian, and a few symbols). Each character is one
//! sprite that samples its cell; the game works out positions and spacing
//! itself.
//!
//! Upscaled, those 10x20 cells look soft or blocky. This module builds a
//! copy of the sheet [`SCALE`] times larger, with every known character
//! drawn from a vector font (Belleza, SIL Open Font Licence, an open
//! face close to the game's Optima-style sans) placed exactly where the
//! original glyph sits in its cell: same baseline, same cap height, same
//! ink centre. The sprites, their texel rectangles and the spacing are
//! untouched, so the layout is the game's own; only the texels they read
//! are sharper. The renderer samples the copy with bilinear filtering
//! through the same high-resolution path it uses for upscaled frame
//! buffers.
//!
//! The sheet is recognised by its shape (format, size, which cells hold
//! ink), not by address, so it works wherever the game loads it. A sheet
//! that does not match is drawn as before. Characters the font lacks keep
//! their original pixels.

#[path = "words.rs"]
mod words;
#[path = "hud.rs"]
pub(crate) mod hud;
#[path = "textpic.rs"]
pub(crate) mod textpic;
pub(crate) use hud::upscale_bilinear;

use sor_fast::HashMap;
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;

use ab_glyph::{Font, FontRef, PxScale};
use sor_gs::draw::Command;
use sor_gs::LocalMemory;
use sor_gs::regs::psm;
use crate::prompts::PromptSet;
use sor_gs::tex::{Replacement, Texture, TextureReplacer};

/// High-resolution texels per original texel. 8 covers 4K comfortably (the
/// sheet's texels reach about 5.5 screen pixels there).
pub const SCALE: u32 = 8;

/// Extra stroke weight, in high-resolution pixels on each side.
const BOLD: usize = 1;

const CELL_W: u32 = 10;
const CELL_H: u32 = 20;
const PER_ROW: u32 = 51;

/// The font shipped for this (SIL OFL 1.1; licence next to the file).
static FONT_TTF: &[u8] = include_bytes!("../assets/fonts/Belleza-Regular.ttf");

/// Cell index to character. Cells not listed are blank or unknown.
fn charset() -> Vec<(u32, char)> {
    let mut t: Vec<(u32, char)> = Vec::new();
    let mut run = |start: u32, s: &str| {
        for (k, c) in s.chars().enumerate() {
            t.push((start + k as u32, c));
        }
    };
    run(0, "0123456789!?()");
    run(15, "&:;,.\"'~-+/@$");
    run(28, "ABCDEFGHIJKLMNOPQRSTUV");
    run(51, "WXYZabcdefghijklmnopqrstuvwxyz[]¡¿®°ÀÁÂÄÇÈÉÊËÌÍÎÏÑ");
    run(102, "ÒÓÔÖÚÛÜßàáâäçèéêëìíîïñòóôöùúûüŒœ");
    run(136, "×÷„Úºª");
    t
}

/// How much of an outlined character's halo offset is kept with crisp
/// text. The game outlines headings by drawing the character eight times
/// around itself, two pixels out horizontally and one line vertically,
/// and darkening; at the PS2's resolution those copies merge into a soft
/// rim, but with sharp, thin strokes they show as separate copies. Half
/// the offset keeps them touching the stroke, so they read as one rim.
const HALO_KEEP: f32 = 0.5;

/// Cells that are blank in the game's sheet (used to recognise it).
const BLANK: [u32; 3] = [14, 50, 101];

/// A high-resolution copy of a font sheet.
#[derive(Debug)]
pub struct HiRes {
    /// Cache id of the copy (derived from the original's).
    pub id: u64,
    pub width: u32,
    pub height: u32,
    pub texels: Vec<u32>,
    /// Its smaller levels (`sheets`).
    pub levels: crate::sheets::Levels,
}

/// `SOR_TEXT_ART_SYNC=1`: sheets are made, and sent to the GPU, in the
/// picture that first needs them.
pub(crate) fn made_in_place() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_TEXT_ART_SYNC").as_deref() == Ok("1"))
}

/// Something drawn for a game texture on a worker thread. Until it is made
/// the game's own texture is drawn: making a sheet's copy where it was first
/// needed held up the first picture after a load.
pub(crate) enum Made<T> {
    /// (`None`: not a texture that gets a copy.)
    Ready(Option<Arc<T>>),
    Making(Receiver<Option<Arc<T>>>),
}

impl<T: crate::sheets::Made2d + Send + Sync + 'static> Made<T> {
    /// `SOR_TEXT_ART_SYNC=1`: made in place, as before.
    pub(crate) fn start(make: impl FnOnce() -> Option<T> + Send + 'static) -> Self {
        if made_in_place() {
            let _prof = crate::prof::time(crate::prof::Part::TextArt);
            return Made::Ready(make().map(Arc::new));
        }
        let (tx, rx) = channel();
        let spawned = std::thread::Builder::new().name("text art".into()).spawn(move || {
            let t0 = std::time::Instant::now();
            let r = make().map(crate::sheets::shared);
            if sor_fast::env::var_os("SOR_PERF_SLOW_MS").is_some() && !sor_native::slow_quiet() {
                eprintln!("text art: made in the background in {:.1} ms", t0.elapsed().as_secs_f64() * 1000.0);
            }
            let _ = tx.send(r);
        });
        if spawned.is_ok() {
            Made::Making(rx)
        } else {
            Made::Ready(None)
        }
    }

    /// The copy, when it is made.
    pub(crate) fn get(&mut self) -> Option<Arc<T>> {
        if let Made::Making(rx) = self {
            match rx.try_recv() {
                Ok(r) => *self = Made::Ready(r),
                Err(TryRecvError::Empty) => return None,
                Err(TryRecvError::Disconnected) => *self = Made::Ready(None),
            }
        }
        match self {
            Made::Ready(r) => r.clone(),
            Made::Making(_) => None,
        }
    }

    /// Known to have no copy.
    pub(crate) fn is_none(&self) -> bool {
        matches!(self, Made::Ready(None))
    }
}

/// A picture's copy (`textpic`).
struct PicCopy {
    /// The button icons it shows, for a picture that names buttons.
    set: Option<Option<u64>>,
    made: Made<HiRes>,
}

/// Recognises font sheets and keeps their high-resolution copies.
pub struct FontSwap {
    font: FontRef<'static>,
    chars: Vec<(u32, char)>,
    /// The title screen's start line for the device in use (see
    /// [`words::WordSwap::build`]).
    title: Option<String>,
    /// Original texture id -> its copy (`None`: not the font sheet).
    cache: HashMap<u64, Made<HiRes>>,
    /// Pictures with words in them (`textpic`), by texture id and whether
    /// the copy is of the 16:9 version (`None`: no such picture).
    pics: HashMap<(u64, bool), Option<PicCopy>>,
    debug: bool,
}

impl Default for FontSwap {
    fn default() -> Self {
        Self::new()
    }
}

impl FontSwap {
    pub fn new() -> Self {
        FontSwap {
            font: FontRef::try_from_slice(FONT_TTF).expect("bundled font"),
            chars: charset(),
            title: None,
            cache: HashMap::new(),
            pics: HashMap::new(),
            debug: sor_fast::env::var_os("SOR_FONT_DEBUG").is_some(),
        }
    }

    /// Sets the words that replace "Press Start Button" (`None`: the
    /// game's own).
    pub fn set_title(&mut self, title: Option<String>) {
        if self.title != title {
            self.title = title;
            self.cache.clear();
        }
    }

    /// The high-resolution copy for `t` if it is the game's font sheet.
    pub fn hires(&mut self, t: &Texture) -> Option<Arc<HiRes>> {
        // The HUD sheets: 8-bit (title words, "Salvos!", "Total") and the
        // 4-bit letter sheet of the bonus names.
        let hud_psm = matches!(t.tex0.psm(), psm::T8 | psm::T8H) || (t.height == 256 && matches!(t.tex0.psm(), psm::T4 | psm::T4HL | psm::T4HH));
        if t.width == 256 && (t.height == 256 || t.height == 128) && hud_psm {
            if let Some(c) = self.cache.get_mut(&t.id) {
                return c.get();
            }
            let words = words::WordSwap::recognise(t);
            let made = if words || hud::HudSwap::recognise(t).is_some() {
                if self.debug {
                    eprintln!("font: {} words at {:#x}", if words { "title-menu" } else { "HUD" }, t.tex0.tbp0());
                }
                let (t, title) = (t.clone(), self.title.clone());
                Made::start(move || {
                    let r = if words { words::WordSwap::new().build(&t, title.as_deref()) } else { hud::HudSwap::new().build(&t) };
                    if let (Some(h), Some(dir)) = (&r, sor_fast::env::var_os("SOR_FONT_DUMP")) {
                        // Raw RGBA8 of the copy, for checking it by eye.
                        let raw: Vec<u8> = h.texels.iter().flat_map(|v| v.to_le_bytes()).collect();
                        let name = format!("hires_{:x}_{}x{}.rgba", t.tex0.tbp0(), h.width, h.height);
                        let _ = std::fs::write(std::path::Path::new(&dir).join(name), raw);
                    }
                    r
                })
            } else {
                Made::Ready(None)
            };
            return self.keep(t.id, made);
        }
        if t.width != 512 || t.height < 3 * CELL_H || !matches!(t.tex0.psm(), psm::T4 | psm::T4HL | psm::T4HH) {
            return None;
        }
        if let Some(c) = self.cache.get_mut(&t.id) {
            return c.get();
        }
        let sheet = t.clone();
        self.keep(t.id, Made::start(move || FontSwap::new().build(&sheet)))
    }

    /// The copy of `t` with its painted words redrawn, if it is one of the
    /// game's pictures with words (see `textpic`). `wide`: the 16:9 version
    /// it is drawn with; otherwise a texture pack's copy (`packs`) is used
    /// for the rest of the picture when there is one. `set`: the button
    /// icons in use, for a picture that names buttons.
    pub fn picture(&mut self, t: &Texture, wide: Option<&Arc<Replacement>>, packs: Option<&mut Box<dyn TextureReplacer>>, set: Option<&PromptSet>) -> Option<Arc<HiRes>> {
        if !matches!(t.tex0.psm(), psm::T8 | psm::T8H | psm::T4 | psm::T4HL | psm::T4HH) {
            return None;
        }
        let key = (t.id, wide.is_some());
        if let Some(c) = self.pics.get_mut(&key) {
            let c = c.as_mut()?;
            if c.set.is_none_or(|s| s == set.map(PromptSet::id)) {
                return c.made.get();
            }
        }
        if self.pics.len() > 1024 {
            self.pics.retain(|_, m| m.is_some());
        }
        if self.pics.values().flatten().count() > 24 {
            self.pics.clear();
        }
        let Some(pic) = textpic::find(t.id, t.width, t.height, &t.texels) else {
            self.pics.insert(key, None);
            return None;
        };
        let (base, is_wide) = match (wide, packs) {
            (Some(w), _) => (Some(w.clone()), true),
            (None, Some(p)) => {
                let r = p.replace_ui(t);
                if r.is_none() && p.pending(t.id) {
                    // Still being read: ask again next picture.
                    return None;
                }
                (r, false)
            }
            (None, None) => (None, false),
        };
        if self.debug {
            eprintln!("font: picture {:016x} at {:#x}, wide {is_wide}", t.id, t.tex0.tbp0());
        }
        let shows = pic.has_pads().then(|| set.map(PromptSet::id));
        let (t, set) = (t.clone(), set.cloned());
        let mut made = Made::start(move || {
            let base = base.as_ref().map(|b| textpic::Base { width: b.width, height: b.height, texels: &b.texels, wide: is_wide });
            Some(textpic::build(pic, t.id, &t.texels, base, set.as_ref()))
        });
        let r = made.get();
        self.pics.insert(key, Some(PicCopy { set: shows, made }));
        r
    }

    /// [`Self::picture`] for the PC's own screens: the copy of a picture of
    /// the game's read from its files, made here and now.
    pub fn redraw_picture(id: u64, width: u32, height: u32, texels: &[u32]) -> Option<HiRes> {
        textpic::find(id, width, height, texels).map(|p| textpic::build(p, id, texels, None, None))
    }

    /// Remembers a sheet's copy. A full cache drops the textures that have
    /// none first, so an area change does not make the sheets again.
    fn keep(&mut self, id: u64, mut made: Made<HiRes>) -> Option<Arc<HiRes>> {
        if self.cache.len() > 64 {
            self.cache.retain(|_, m| !m.is_none());
            if self.cache.len() > 32 {
                self.cache.clear();
            }
        }
        let r = made.get();
        self.cache.insert(id, made);
        r
    }

    /// Pulls in the halo copies of outlined characters (see [`HALO_KEEP`]).
    /// A halo copy is a font-sheet quad followed, within the next eight
    /// draws, by the same character's main quad: same texture and texel
    /// rectangle, a greater depth, a few pixels away. (The GS merges the
    /// eight copies into one draw when nothing changes between them, so
    /// this works quad by quad.) Returns, in command order, each affected
    /// draw's index and the shift for each of its quads (six vertices).
    pub fn halo_shifts(&mut self, cmds: &[Command], mem: &LocalMemory) -> Vec<(usize, Vec<[f32; 2]>)> {
        let mut out = Vec::new();
        let mut is_sheet: HashMap<u64, bool> = HashMap::new();
        for (i, c) in cmds.iter().enumerate() {
            let Some((id, quads)) = sheet_quads(c) else { continue };
            let Command::Draw(d) = c else { continue };
            let sheet = match is_sheet.get(&id) {
                Some(&v) => v,
                None => {
                    let v = d.texture.as_ref().is_some_and(|t| self.hires(t.get(mem)).is_some());
                    is_sheet.insert(id, v);
                    v
                }
            };
            if !sheet {
                continue;
            }
            let later: Vec<(u64, Vec<Quad>)> = cmds.iter().skip(i + 1).take(8).filter_map(sheet_quads).collect();
            let mut any = false;
            let shifts: Vec<[f32; 2]> = quads
                .iter()
                .map(|q| {
                    let main = later
                        .iter()
                        .filter(|l| l.0 == id)
                        .flat_map(|l| l.1.iter())
                        .find(|m| m.uv == q.uv && m.z > q.z && (m.pos[0] - q.pos[0]).abs() <= 4.0 && (m.pos[1] - q.pos[1]).abs() <= 4.0);
                    match main {
                        Some(m) if m.pos != q.pos => {
                            any = true;
                            let k = 1.0 - HALO_KEEP;
                            [(m.pos[0] - q.pos[0]) * k, (m.pos[1] - q.pos[1]) * k]
                        }
                        _ => [0.0; 2],
                    }
                })
                .collect();
            if any {
                out.push((i, shifts));
            }
        }
        out
    }

    fn build(&self, t: &Texture) -> Option<HiRes> {
        let sheet = Sheet::read(t)?;
        // Recognise the sheet: every listed character has ink and the
        // known blanks have none. Rows below the Latin set (the boot-time
        // sheet carries Japanese there) keep their original pixels.
        let ink = |i: u32| sheet.cell_ink(i);
        let listed_ok = self.chars.iter().all(|&(i, _)| ink(i) > 0.5);
        let blanks_ok = BLANK.iter().all(|&i| ink(i) == 0.0);
        if !(listed_ok && blanks_ok) {
            if self.debug {
                eprintln!(
                    "font: 512x{} 4-bit texture {:#x} is not the font sheet (listed {listed_ok}, blanks {blanks_ok})",
                    t.height,
                    t.tex0.tbp0()
                );
            }
            return None;
        }
        // The copy covers the rows that hold ink.
        let rows = (0..t.height / CELL_H)
            .filter(|&r| (r * CELL_H..(r + 1) * CELL_H).any(|y| (0..t.width).any(|x| sheet.cov(x, y) > 0.0)))
            .max()
            .map_or(3, |r| r + 1)
            .max(3);
        // Cell 26 is '@' in the boot sheet and '®' in the game's (where it
        // repeats cell 85).
        let mut chars = self.chars.clone();
        if sheet.same_cells(26, 85) {
            for e in &mut chars {
                if e.0 == 26 {
                    e.1 = '®';
                }
            }
        }

        // Baseline and cap height from the capitals (median over A-Z less
        // J and Q, which reach below the baseline).
        let mut tops = Vec::new();
        let mut bots = Vec::new();
        for &(i, c) in &chars {
            if c.is_ascii_uppercase() && c != 'J' && c != 'Q' && i < 102 {
                if let Some((top, bot)) = sheet.ink_rows(i) {
                    tops.push(top);
                    bots.push(bot);
                }
            }
        }
        tops.sort_by(f32::total_cmp);
        bots.sort_by(f32::total_cmp);
        let top = tops[tops.len() / 2];
        let base = bots[bots.len() / 2];
        let cap = (base - top).max(4.0);

        let s = SCALE;
        let (w, h) = (t.width * s, rows * CELL_H * s);
        let mut cov = vec![0f32; (w * h) as usize];
        // Unknown cells (and characters the font lacks) keep their pixels.
        let mut keep = vec![true; (rows * PER_ROW) as usize];
        let probe = self.font.glyph_id('H').with_scale(PxScale::from(1000.0));
        let hb = self.font.outline_glyph(probe)?.px_bounds();
        let px = 1000.0 * cap * s as f32 / hb.height();
        // The game's face is narrower than the replacement: squeeze it
        // to the original widths. One factor for the whole font (the
        // median over letters) keeps the strokes even; each glyph may
        // differ from it a little to keep its spacing, and is always
        // narrowed to fit the texels its sprite shows.
        let width_at = |c: char, sx: f32| -> Option<f32> {
            let g = self.font.glyph_id(c);
            if g.0 == 0 {
                return None;
            }
            let og = self.font.outline_glyph(g.with_scale(PxScale { x: sx, y: px }))?;
            Some(og.px_bounds().width())
        };
        let mut ratios: Vec<f32> = chars
            .iter()
            .filter(|&&(_, c)| c.is_ascii_alphanumeric())
            .filter_map(|&(i, c)| Some(sheet.ink_width(i)? * s as f32 / width_at(c, px)?))
            .collect();
        ratios.sort_by(f32::total_cmp);
        let squeeze = ratios.get(ratios.len() / 2).copied().unwrap_or(1.0).clamp(0.5, 1.2);
        // Usable width inside a cell: the sprite reads texels 0.5..9.5.
        let room = (CELL_W as f32 - 1.2) * s as f32;
        for &(i, c) in &chars {
            let gid = self.font.glyph_id(c);
            if gid.0 == 0 {
                continue;
            }
            let Some(w1) = width_at(c, px) else { continue };
            let mut sx = px * squeeze;
            if let Some(ow) = sheet.ink_width(i) {
                let own = ow * s as f32 / w1;
                sx = px * own.clamp(squeeze * 0.85, squeeze * 1.15);
            }
            if w1 * sx / px > room {
                sx = px * room / w1;
            }
            let Some(og) = self.font.outline_glyph(gid.with_scale_and_position(
                PxScale { x: sx, y: px },
                ab_glyph::point(0.0, 0.0),
            )) else {
                continue;
            };
            let b = og.px_bounds();
            // Padded by BOLD on every side for the thickening.
            let pad = BOLD as i32;
            let gw = b.width().ceil() as i32 + 1 + 2 * pad;
            let gh = b.height().ceil() as i32 + 1 + 2 * pad;
            let mut g = vec![0f32; (gw * gh) as usize];
            og.draw(|x, y, v| {
                let (x, y) = (x as i32 + pad, y as i32 + pad);
                if x < gw && y < gh {
                    g[(y * gw + x) as usize] = v.min(1.0);
                }
            });
            // The game's face is a little heavier: thicken the strokes.
            if BOLD > 0 {
                g = thicken(&g, gw as usize, gh as usize, BOLD);
            }
            // Ink centre of the drawn glyph, in its own pixels.
            let (mut sw, mut sx) = (0f32, 0f32);
            for y in 0..gh {
                for x in 0..gw {
                    let v = g[(y * gw + x) as usize];
                    sw += v;
                    sx += v * (x as f32 + 0.5);
                }
            }
            if sw == 0.0 {
                continue;
            }
            let Some(ocx) = sheet.ink_cx(i) else { continue };
            let (cx0, cy0) = ((i % PER_ROW) * CELL_W, (i / PER_ROW) * CELL_H);
            // Glyph origin sits on the baseline; b.min is relative to it.
            let ox = (cx0 as f32 + ocx) * s as f32 - sx / sw;
            let oy = (cy0 as f32 + base) * s as f32 + b.min.y - pad as f32;
            let (x_lo, x_hi) = ((cx0 * s) as i32, ((cx0 + CELL_W) * s) as i32);
            // Keep the ink inside the texels the sprite shows (0.5..9.5,
            // with the filter's reach).
            let margin = (0.6 * s as f32) as i32;
            let (mut ox, oy) = (ox.round() as i32, oy.round() as i32);
            ox = ox.min(x_hi - margin - gw).max(x_lo + margin);
            let (y_lo, y_hi) = ((cy0 * s) as i32, ((cy0 + CELL_H) * s) as i32);
            for y in 0..gh {
                for x in 0..gw {
                    let (dx, dy) = (ox + x, oy + y);
                    if dx >= x_lo && dx < x_hi && dy >= y_lo && dy < y_hi {
                        let o = &mut cov[(dy as u32 * w + dx as u32) as usize];
                        *o = (*o + g[(y * gw + x) as usize]).min(1.0);
                    }
                }
            }
            keep[i as usize] = false;
        }
        // Copy the original pixels of cells nobody redrew.
        for (i, &k) in keep.iter().enumerate() {
            if !k {
                continue;
            }
            let (cx0, cy0) = ((i as u32 % PER_ROW) * CELL_W, (i as u32 / PER_ROW) * CELL_H);
            for y in cy0 * s..(cy0 + CELL_H) * s {
                for x in cx0 * s..((cx0 + CELL_W) * s).min(w) {
                    cov[(y * w + x) as usize] = sheet.cov(x / s, y / s);
                }
            }
        }
        let texels = cov.iter().map(|&v| sheet.color(v)).collect();
        if self.debug {
            eprintln!(
                "font: font sheet at {:#x}: cap {cap:.2} texels, baseline {base:.2}, font size {:.1} px, squeeze {squeeze:.2}, at {s}x",
                t.tex0.tbp0(),
                px / s as f32
            );
        }
        Some(HiRes {
            id: t.id ^ 0x666f_6e74_0000_0000 ^ s as u64,
            width: w,
            height: h,
            texels,
            levels: Default::default(),
        })
    }
}

/// The original sheet as ink coverage 0..1 plus its two end colours.
struct Sheet<'a> {
    t: &'a Texture,
    bg: [f32; 4],
    ink: [f32; 4],
    span: f32,
}

fn rgba(v: u32) -> [f32; 4] {
    [
        (v & 0xff) as f32,
        ((v >> 8) & 0xff) as f32,
        ((v >> 16) & 0xff) as f32,
        (v >> 24) as f32,
    ]
}

fn dist(a: [f32; 4], b: [f32; 4]) -> f32 {
    a.iter().zip(b).map(|(x, y)| (x - y).abs()).sum()
}

impl<'a> Sheet<'a> {
    fn read(t: &'a Texture) -> Option<Self> {
        // Background: a blank cell's colour (cell 14 is a space).
        let bg = rgba(t.texels[(10 * t.width + 145) as usize]);
        let mut ink = bg;
        let mut span = 0f32;
        for y in 0..t.height {
            for x in 0..t.width {
                let c = rgba(t.texels[(y * t.width + x) as usize]);
                let d = dist(c, bg);
                if d > span {
                    span = d;
                    ink = c;
                }
            }
        }
        (span > 0.0).then_some(Sheet { t, bg, ink, span })
    }

    fn cov(&self, x: u32, y: u32) -> f32 {
        let c = rgba(self.t.texels[(y * self.t.width + x) as usize]);
        (dist(c, self.bg) / self.span).clamp(0.0, 1.0)
    }

    fn color(&self, v: f32) -> u32 {
        let mut o = 0u32;
        for ch in 0..4 {
            let c = self.bg[ch] + (self.ink[ch] - self.bg[ch]) * v;
            o |= (c.round().clamp(0.0, 255.0) as u32) << (8 * ch);
        }
        o
    }

    fn cell_origin(i: u32) -> (u32, u32) {
        ((i % PER_ROW) * CELL_W, (i / PER_ROW) * CELL_H)
    }

    fn cell_ink(&self, i: u32) -> f32 {
        let (x0, y0) = Self::cell_origin(i);
        let mut s = 0.0;
        for y in y0..y0 + CELL_H {
            for x in x0..(x0 + CELL_W).min(self.t.width) {
                s += self.cov(x, y);
            }
        }
        s
    }

    /// First and one-past-last row (in the cell) with solid ink.
    fn ink_rows(&self, i: u32) -> Option<(f32, f32)> {
        let (x0, y0) = Self::cell_origin(i);
        let rows: Vec<u32> = (0..CELL_H)
            .filter(|&r| (x0..x0 + CELL_W).any(|x| self.cov(x, y0 + r) >= 0.5))
            .collect();
        Some((*rows.first()? as f32, *rows.last()? as f32 + 1.0))
    }

    /// Whether two cells hold the same pixels.
    fn same_cells(&self, a: u32, b: u32) -> bool {
        let ((ax, ay), (bx, by)) = (Self::cell_origin(a), Self::cell_origin(b));
        (0..CELL_H).all(|y| (0..CELL_W).all(|x| self.cov(ax + x, ay + y) == self.cov(bx + x, by + y)))
    }

    /// Width of the solid ink (columns at least half covered), in texels.
    fn ink_width(&self, i: u32) -> Option<f32> {
        let (x0, y0) = Self::cell_origin(i);
        let cols: Vec<u32> = (0..CELL_W)
            .filter(|&c| (y0..y0 + CELL_H).any(|y| self.cov(x0 + c, y) >= 0.5))
            .collect();
        Some((*cols.last()? - *cols.first()? + 1) as f32)
    }

    /// Ink centre across the cell, in texels from its left edge.
    fn ink_cx(&self, i: u32) -> Option<f32> {
        let (x0, y0) = Self::cell_origin(i);
        let (mut sw, mut sx) = (0f32, 0f32);
        for y in y0..y0 + CELL_H {
            for x in 0..CELL_W {
                let v = self.cov(x0 + x, y);
                sw += v;
                sx += v * (x as f32 + 0.5);
            }
        }
        (sw > 0.0).then(|| sx / sw)
    }
}

/// One textured quad of a draw (six vertices).
struct Quad {
    /// Texel rectangle (u0, v0, u1, v1).
    uv: [f32; 4],
    /// Top-left corner.
    pos: [f32; 2],
    z: u32,
}

/// A draw's quads, if it is drawn from a 512-wide 4-bit texture (a
/// possible font sheet) in texel coordinates; with the texture's `TEX0`
/// (address, format and palette: the same value means the same sheet).
fn sheet_quads(c: &Command) -> Option<(u64, Vec<Quad>)> {
    let Command::Draw(d) = c else { return None };
    let t = d.texture.as_ref()?;
    if !d.state.fst || t.width != 512 || !matches!(t.tex0.psm(), psm::T4 | psm::T4HL | psm::T4HH) {
        return None;
    }
    if d.vertices.is_empty() || d.vertices.len() % 6 != 0 {
        return None;
    }
    let quads = d
        .vertices
        .chunks_exact(6)
        .map(|q| {
            let mut uv = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
            let mut pos = [f32::MAX, f32::MAX];
            for v in q {
                uv = [uv[0].min(v.s), uv[1].min(v.t), uv[2].max(v.s), uv[3].max(v.t)];
                pos = [pos[0].min(v.x), pos[1].min(v.y)];
            }
            Quad { uv, pos, z: q.iter().map(|v| v.z).max().unwrap_or(0) }
        })
        .collect();
    Some((t.tex0.0, quads))
}

/// How far `ui.wgsl` softens the dark copies of an outlined character, in
/// texels (its `SOFT`).
const SOFT: f32 = 1.0;

/// A dark copy's quad (six vertices, texel coordinates) for the softened
/// read: wider by its reach, so the edge does not end at the character's
/// cell, with the cell itself in `q` and `fog` (free here: texel coordinates
/// and no fog) as first texel * 64 + size, so nothing of the next character
/// on the sheet is read.
pub(crate) fn widen_soft(q: &mut [crate::GpuVertex]) {
    let mut cell = [0.0; 2];
    for (i, cell) in cell.iter_mut().enumerate() {
        let (mut p, mut t) = ([f32::MAX, f32::MIN], [f32::MAX, f32::MIN]);
        for v in q.iter() {
            p = [p[0].min(v.pos[i]), p[1].max(v.pos[i])];
            t = [t[0].min(v.stq[i]), t[1].max(v.stq[i])];
        }
        let (first, size) = (t[0].floor(), (t[1].ceil() - t[0].floor()).min(63.0));
        *cell = first.max(0.0) * 64.0 + size;
        if t[1] - t[0] < 0.5 || p[1] - p[0] < 1e-3 {
            continue;
        }
        let k = (p[1] - p[0]) / (t[1] - t[0]);
        for v in q.iter_mut() {
            let out = if v.pos[i] > (p[0] + p[1]) * 0.5 { SOFT } else { -SOFT };
            let along = if v.stq[i] > (t[0] + t[1]) * 0.5 { SOFT } else { -SOFT };
            v.pos[i] += out * k;
            v.stq[i] += along;
        }
    }
    for v in q {
        v.stq[2] = cell[0];
        v.fog = cell[1];
    }
}

/// Grows coverage by `r` pixels each way (a max filter, horizontal then
/// vertical).
pub(crate) fn thicken(g: &[f32], w: usize, h: usize, r: usize) -> Vec<f32> {
    let mut a = vec![0f32; w * h];
    for y in 0..h {
        for x in 0..w {
            let lo = x.saturating_sub(r);
            let hi = (x + r).min(w - 1);
            a[y * w + x] = (lo..=hi).map(|k| g[y * w + k]).fold(0.0, f32::max);
        }
    }
    let mut b = vec![0f32; w * h];
    for y in 0..h {
        for x in 0..w {
            let lo = y.saturating_sub(r);
            let hi = (y + r).min(h - 1);
            b[y * w + x] = (lo..=hi).map(|k| a[k * w + x]).fold(0.0, f32::max);
        }
    }
    b
}
