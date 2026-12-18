//! Wide pictures: 16:9 (or wider) versions of the game's full-screen 4:3
//! art (title, menus, briefings), so those screens fill a wide display
//! instead of being shown at 4:3 in the middle.
//!
//! The renderer finds each full-screen picture the game draws with no 3D
//! behind it (`sor_gs::tex::ArtScreen`: the textures that cover the screen,
//! where each goes) and asks for its wide version by the picture's key.
//!
//! Folder layout (`wide-art` beside the game's other folders):
//! * `_dump/<key>.png`: each picture seen, at 4:3 as the game drew it, the
//!   one to extend; `_dump/<key>.txt` says what it is made of.
//! * `<key>*.png` anywhere else in the folder (not in folders whose name
//!   starts with `_`): the wide version, any size,
//!   at the picture's full height. Its shape is its aspect: a 16:9 file is
//!   used on 16:9 screens (within 3%); several shapes may sit side by side.
//!   Its middle 4:3 should match the dump, since the game's other 2D (text,
//!   cursor, boxes) is placed over that part.
//!
//! Mods can ship wide pictures too: a `wide-art` folder inside the mod,
//! same layout (see [`WideArtDir::with_packs`]); turning the mod off in
//! `mods/load-order.txt` turns its pictures off, and `wide_art = false` in
//! `mods/mods.ini` turns all wide pictures off (4:3 with side bars).
//!
//! A wide picture is cut into one texture replacement per piece, so the
//! game draws it with its own draws, stretched across the whole screen.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Sender};
use std::sync::Arc;

use sor_gs::tex::{ArtScreen, Replacement, Texture, WideArt};

use crate::texpack::{decode_png, encode_png};

/// Calls in a row with the same picture before it is dumped.
const STABLE: u32 = 20;

/// Most texels on a side of one cut piece.
const MAX_SIDE: f32 = 8192.0;

pub struct WideArtDir {
    /// Wide files by picture key: (aspect, path).
    files: HashMap<u64, Vec<(f32, PathBuf)>>,
    /// Cut pieces by (key, aspect in thousandths); `None` = no file fits.
    cut: HashMap<(u64, u32), Option<Vec<Arc<Replacement>>>>,
    /// Decoded wide files.
    images: HashMap<PathBuf, Option<Arc<(u32, u32, Vec<u32>)>>>,
    dump: Option<(HashSet<u64>, Sender<(u64, Vec<u32>, u32, u32, String)>)>,
    /// The last picture asked for and how many calls in a row: only one
    /// held a while is dumped (movies change every frame).
    last: (u64, u32),
}

impl WideArtDir {
    /// Reads `dir` (missing is fine: nothing replaced). `dump`: write each
    /// picture seen to `dir/_dump`.
    pub fn new(dir: &Path, dump: bool) -> WideArtDir {
        WideArtDir::with_packs(dir, &[], dump)
    }

    /// As [`WideArtDir::new`], with wide pictures also from `packs` (each
    /// mod's `wide-art` folder, in load order, same layout). For a picture
    /// found in several places the last wins, and `dir` comes last: a later
    /// mod replaces an earlier one's picture, and the player's own
    /// `wide-art` folder replaces any mod's.
    pub fn with_packs(dir: &Path, packs: &[PathBuf], dump: bool) -> WideArtDir {
        let mut files: HashMap<u64, Vec<(f32, PathBuf)>> = HashMap::new();
        for src in packs.iter().map(PathBuf::as_path).chain(std::iter::once(dir)) {
            let mut found = Vec::new();
            scan(src, &mut found);
            let mut mine: HashMap<u64, Vec<(f32, PathBuf)>> = HashMap::new();
            for (key, p) in found {
                match png_size(&p) {
                    Some((w, h)) if w > 0 && h > 0 => mine.entry(key).or_default().push((w as f32 / h as f32, p)),
                    _ => eprintln!("wide art: can't read {}", p.display()),
                }
            }
            files.extend(mine);
        }
        let dump = dump.then(|| {
            let out = dir.join("_dump");
            let mut seen = HashSet::new();
            if let Ok(rd) = std::fs::read_dir(&out) {
                for e in rd.flatten() {
                    let n = e.file_name().to_string_lossy().into_owned();
                    if let Some(k) = n.strip_suffix(".png").and_then(|s| u64::from_str_radix(s, 16).ok()) {
                        seen.insert(k);
                    }
                }
            }
            let (tx, rx) = channel::<(u64, Vec<u32>, u32, u32, String)>();
            let _ = std::thread::Builder::new().name("wide art dump".into()).spawn(move || {
                let _ = std::fs::create_dir_all(&out);
                for (key, px, w, h, txt) in rx {
                    let p = out.join(format!("{key:016x}.png"));
                    if let Err(e) = encode_png(&p, w, h, &px) {
                        eprintln!("wide art: dump {}: {e}", p.display());
                    }
                    let _ = std::fs::write(out.join(format!("{key:016x}.txt")), txt);
                }
            });
            (seen, tx)
        });
        if !files.is_empty() {
            eprintln!(
                "wide art: {} wide pictures from {} and {} mod pack(s)",
                files.values().map(Vec::len).sum::<usize>(),
                dir.display(),
                packs.len()
            );
        }
        WideArtDir { files, cut: HashMap::new(), images: HashMap::new(), dump, last: (0, 0) }
    }

    fn image(&mut self, p: &Path) -> Option<Arc<(u32, u32, Vec<u32>)>> {
        self.images
            .entry(p.to_path_buf())
            .or_insert_with(|| match decode_png(p) {
                Ok(i) => Some(Arc::new(i)),
                Err(e) => {
                    eprintln!("wide art: {}: {e}", p.display());
                    None
                }
            })
            .clone()
    }
}

impl WideArt for WideArtDir {
    fn pieces(&mut self, screen: &ArtScreen, textures: &[&Texture], aspect: f32) -> Option<Vec<Arc<Replacement>>> {
        let key = screen.key();
        self.last = if self.last.0 == key { (key, self.last.1.saturating_add(1)) } else { (key, 1) };
        if let Some((seen, tx)) = &mut self.dump {
            if self.last.1 >= STABLE && seen.insert(key) {
                let (w, h, px) = composite(screen, textures);
                let _ = tx.send((key, px, w, h, describe(screen)));
            }
        }
        if !self.files.contains_key(&key) {
            return self.whole_texture(screen, textures, aspect);
        }
        let slot = (key, (aspect * 1000.0).round() as u32);
        if let Some(c) = self.cut.get(&slot) {
            return c.clone();
        }
        let path = self
            .files
            .get(&key)
            .and_then(|v| {
                v.iter()
                    .filter(|(a, _)| (a / aspect - 1.0).abs() <= 0.03)
                    .min_by(|x, y| (x.0 - aspect).abs().total_cmp(&(y.0 - aspect).abs()))
            })
            .map(|(_, p)| p.clone());
        let out = path.and_then(|p| self.image(&p)).map(|img| {
            screen
                .strips
                .iter()
                .zip(textures)
                .map(|(s, t)| Arc::new(cut(screen, s, t, &img)))
                .collect::<Vec<_>>()
        });
        self.cut.insert(slot, out.clone());
        out
    }
}

impl WideArtDir {
    /// A picture that is one texture drawn whole across the whole screen,
    /// with a wide file named by the texture's id (from the texture export,
    /// no play needed): the texture with columns added at both sides, its
    /// width `screen aspect / (4/3)` times the original's for the same
    /// height. Used as the replacement as it is.
    fn whole_texture(&mut self, screen: &ArtScreen, textures: &[&Texture], aspect: f32) -> Option<Vec<Arc<Replacement>>> {
        let [s] = &screen.strips[..] else { return None };
        let t = textures.first()?;
        let (tw, th) = (t.width as f32, t.height as f32);
        let whole = s.uv[0] <= 1.0 && s.uv[2] >= tw - 1.0 && s.rect[0] <= 1.0 && s.rect[2] >= screen.width as f32 - 1.0;
        if !whole {
            return None;
        }
        let slot = (s.id, (aspect * 1000.0).round() as u32);
        if let Some(c) = self.cut.get(&slot) {
            return c.clone();
        }
        let want = tw / th * aspect / (4.0 / 3.0);
        let path = self
            .files
            .get(&s.id)?
            .iter()
            .filter(|(a, _)| (a / want - 1.0).abs() <= 0.03)
            .min_by(|x, y| (x.0 - want).abs().total_cmp(&(y.0 - want).abs()))
            .map(|(_, p)| p.clone());
        let out = path.and_then(|p| self.image(&p)).map(|img| {
            let (iw, ih) = (img.0, img.1);
            // Keep the game's alpha where the original has texels.
            let texels = img
                .2
                .iter()
                .enumerate()
                .map(|(n, &c)| {
                    let (x, y) = (n as u32 % iw, n as u32 / iw);
                    let u = ((x as f32 + 0.5) / iw as f32 * tw).floor().clamp(0.0, tw - 1.0) as u32;
                    let v = ((y as f32 + 0.5) / ih as f32 * th).floor().clamp(0.0, th - 1.0) as u32;
                    let a = t.texels.get((v * t.width + u) as usize).map_or(0x80, |c| c >> 24);
                    c & 0xff_ffff | a << 24
                })
                .collect();
            vec![Arc::new(Replacement { id: t.id ^ 0x7769_6465_7465_7821, width: iw, height: ih, texels, maps: Vec::new() })]
        });
        self.cut.insert(slot, out.clone());
        out
    }
}

/// The 4:3 picture as drawn: each strip's texels laid where it goes.
fn composite(screen: &ArtScreen, textures: &[&Texture]) -> (u32, u32, Vec<u32>) {
    // Written at 4:3, the shape it is shown at (frame buffers are often
    // half height).
    let w = screen.width.max(1);
    let h = (w * 3).div_ceil(4);
    let ys = screen.height.max(1) as f32 / h as f32;
    let mut px = vec![0x8000_0000u32; (w * h) as usize];
    for (s, t) in screen.strips.iter().zip(textures) {
        let [x0, y0, x1, y1] = s.rect;
        let [u0, v0, u1, v1] = s.uv;
        for y in 0..h {
            for x in (x0.max(0.0) as u32)..(x1.ceil().min(w as f32) as u32) {
                let fx = (x as f32 + 0.5 - x0) / (x1 - x0).max(1e-3);
                let fy = ((y as f32 + 0.5) * ys - y0) / (y1 - y0).max(1e-3);
                if !(0.0..=1.0).contains(&fx) || !(0.0..=1.0).contains(&fy) {
                    continue;
                }
                let u = (u0 + fx * (u1 - u0)).floor().clamp(0.0, t.width as f32 - 1.0) as u32;
                let v = (v0 + fy * (v1 - v0)).floor().clamp(0.0, t.height as f32 - 1.0) as u32;
                if let Some(&c) = t.texels.get((v * t.width + u) as usize) {
                    if c >> 24 != 0 {
                        px[(y * w + x) as usize] = c & 0xff_ffff | 0x8000_0000;
                    }
                }
            }
        }
    }
    (w, h, px)
}

fn describe(screen: &ArtScreen) -> String {
    let mut s = format!(
        "# Full-screen picture {:016x}: {}x{} frame-buffer pixels.\n\
         # Make a wide version named {:016x}.png (or {:016x}_anything.png) in the\n\
         # wide-art folder: the dump (shown at 4:3) extended at both sides to\n\
         # 16:9 (or the screen's shape), any size.\n\
         # texture  size  screen x0 y0 x1 y1  texels u0 v0 u1 v1\n",
        screen.key(),
        screen.width,
        screen.height,
        screen.key(),
        screen.key()
    );
    for t in &screen.strips {
        s += &format!(
            "{:016x} {}x{} {:.1} {:.1} {:.1} {:.1} {:.1} {:.1} {:.1} {:.1}\n",
            t.id, t.tex_w, t.tex_h, t.rect[0], t.rect[1], t.rect[2], t.rect[3], t.uv[0], t.uv[1], t.uv[2], t.uv[3]
        );
    }
    s
}

/// The replacement for one strip: its texture's texel space, filled from
/// the wide image where the strip lands on the (wide) screen.
fn cut(screen: &ArtScreen, s: &sor_gs::tex::ArtStrip, t: &Texture, img: &(u32, u32, Vec<u32>)) -> Replacement {
    let (iw, ih, ipx) = (img.0 as f32, img.1 as f32, &img.2);
    let (fw, fh) = (screen.width.max(1) as f32, screen.height.max(1) as f32);
    let [x0, y0, x1, y1] = s.rect;
    let [u0, v0, u1, v1] = s.uv;
    let (tw, th) = (t.width.max(1) as f32, t.height.max(1) as f32);
    // Image pixels per texel.
    let sx = (iw / fw) * (x1 - x0) / (u1 - u0).max(1e-3);
    let sy = (ih / fh) * (y1 - y0) / (v1 - v0).max(1e-3);
    let rw = (tw * sx).ceil().clamp(1.0, MAX_SIDE) as u32;
    let rh = (th * sy).ceil().clamp(1.0, MAX_SIDE) as u32;
    let sample = |x: f32, y: f32| -> u32 {
        // Bilinear, clamped to the image.
        let x = (x - 0.5).clamp(0.0, iw - 1.0);
        let y = (y - 0.5).clamp(0.0, ih - 1.0);
        let (xa, ya) = (x.floor() as u32, y.floor() as u32);
        let (xb, yb) = ((xa + 1).min(img.0 - 1), (ya + 1).min(img.1 - 1));
        let (fx, fy) = (x - xa as f32, y - ya as f32);
        let at = |x: u32, y: u32| ipx[(y * img.0 + x) as usize];
        let mut out = 0u32;
        for c in 0..3 {
            let ch = |p: u32| ((p >> (c * 8)) & 0xff) as f32;
            let top = ch(at(xa, ya)) * (1.0 - fx) + ch(at(xb, ya)) * fx;
            let bot = ch(at(xa, yb)) * (1.0 - fx) + ch(at(xb, yb)) * fx;
            out |= ((top * (1.0 - fy) + bot * fy).round() as u32).min(255) << (c * 8);
        }
        out
    };
    let mut texels = Vec::with_capacity((rw * rh) as usize);
    for j in 0..rh {
        let v = (j as f32 + 0.5) * th / rh as f32;
        let y = y0 + (v - v0) * (y1 - y0) / (v1 - v0).max(1e-3);
        let vy = v.clamp(v0, (v1 - 0.5).max(v0)).floor().clamp(0.0, th - 1.0) as u32;
        for i in 0..rw {
            let u = (i as f32 + 0.5) * tw / rw as f32;
            let x = x0 + (u - u0) * (x1 - x0) / (u1 - u0).max(1e-3);
            let ux = u.clamp(u0, (u1 - 0.5).max(u0)).floor().clamp(0.0, tw - 1.0) as u32;
            // The game's alpha (how the piece blends), the picture's colour.
            let a = t.texels.get((vy * t.width + ux) as usize).map_or(0x80, |c| c >> 24);
            texels.push(sample(x / fw * iw, y / fh * ih) | a << 24);
        }
    }
    Replacement { id: t.id ^ 0x7769_6465_5f61_7274 ^ screen.key().rotate_left(17), width: rw, height: rh, texels, maps: Vec::new() }
}

/// `<16 hex digits>*.png` files under `dir`, not in folders starting `_`.
fn scan(dir: &Path, out: &mut Vec<(u64, PathBuf)>) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            // `_dump`, `_source`, `_candidates`...: work folders, not used.
            if p.file_name().is_some_and(|n| !n.to_string_lossy().starts_with('_')) {
                scan(&p, out);
            }
        } else if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("png")) {
            if let Some(id) = p.file_name().and_then(|n| crate::texpack::id_of(&n.to_string_lossy())) {
                out.push((id, p));
            }
        }
    }
}

fn png_size(p: &Path) -> Option<(u32, u32)> {
    let f = std::fs::File::open(p).ok()?;
    let r = png::Decoder::new(std::io::BufReader::new(f)).read_info().ok()?;
    let i = r.info();
    Some((i.width, i.height))
}

#[cfg(test)]
mod tests {
    use super::*;
    use sor_gs::tex::ArtStrip;

    fn tex(id: u64, w: u32, h: u32, c: u32) -> Texture {
        Texture { id, width: w, height: h, texels: vec![c; (w * h) as usize], tex0: Default::default() }
    }

    #[test]
    fn cuts_a_wide_picture_into_its_strips() {
        // Two strips side by side, each a 256x448 texture, on a 512x448
        // screen. The wide picture: 1024x448 (about 16:7), left half red,
        // right half blue.
        let screen = ArtScreen {
            width: 512,
            height: 448,
            strips: vec![
                ArtStrip { id: 1, tex_w: 256, tex_h: 448, rect: [0.0, 0.0, 256.0, 448.0], uv: [0.0, 0.0, 256.0, 448.0] },
                ArtStrip { id: 2, tex_w: 256, tex_h: 448, rect: [256.0, 0.0, 512.0, 448.0], uv: [0.0, 0.0, 256.0, 448.0] },
            ],
        };
        let mut px = vec![0u32; 1024 * 448];
        for y in 0..448 {
            for x in 0..1024 {
                px[y * 1024 + x] = if x < 512 { 0x0000ff } else { 0xff0000 };
            }
        }
        let img = (1024, 448, px);
        let (a, b) = (tex(1, 256, 448, 0x8000_ff00), tex(2, 256, 448, 0x4000_ff00));
        let ra = cut(&screen, &screen.strips[0], &a, &img);
        let rb = cut(&screen, &screen.strips[1], &b, &img);
        // Twice as wide per texel, same height.
        assert_eq!((ra.width, ra.height), (512, 448));
        assert!(ra.texels.iter().all(|&c| c & 0xff_ffff == 0x0000ff && c >> 24 == 0x80));
        assert!(rb.texels.iter().all(|&c| c & 0xff_ffff == 0xff0000 && c >> 24 == 0x40));
        // The dump puts the textures where they go, at 4:3.
        let (w, h, comp) = composite(&screen, &[&a, &b]);
        assert_eq!((w, h), (512, 384));
        assert_eq!(comp[10] & 0xff_ffff, 0x00ff00);
    }
}
