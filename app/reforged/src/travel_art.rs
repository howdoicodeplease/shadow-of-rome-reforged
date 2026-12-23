//! The game's own map of Rome (the travel map's art), read from the
//! installed game data for the in-game travel map (`travel_menu.rs`).
//!
//! `IMAGE0/0098.bin` (`\Etc\jumpmap00.ldt`) is a LINK pack: part 0 holds
//! the map (512x512, 512x448 used) and the sheet of lit buildings; the
//! `OIM3` parts after it hold the place labels per language (part sub =
//! 1 English, 4 German, 5 French, 6 Spanish, 7 Italian); two `ANM` parts
//! say where each piece goes. The map's layout is the PS2 screen's
//! 512x448 (drawn 4:3), with 32 added to every y.

use std::path::Path;

use sor_machine::pcboot::Language;

/// The pack and the pieces in it.
const PACK: &str = "0098.bin";
const KIND_OIM: u8 = 0x80;
const KIND_ANM: u8 = 0x97;
/// Layout patterns: lit building `no` is pattern `no` of the map layout,
/// the bare map pattern 14; label `no` is pattern `no` + 29 of the label
/// layout.
const MAP_PATTERN: usize = 14;
pub const LIT: usize = 14;
const LABEL_BASE: usize = 29;
/// The layout's y origin (the bare map is drawn at y 32).
const Y0: f32 = 32.0;
/// The map's size in layout units.
pub const W: f32 = 512.0;
pub const H: f32 = 448.0;

/// A picture, premultiplied RGBA 0..1 (PS2 alpha 0x80 = opaque).
pub struct Sheet {
    pub w: u32,
    pub h: u32,
    pub px: Vec<[f32; 4]>,
}

/// A texel (RGBA8, alpha 0x80 = opaque) as [`Sheet`] keeps it.
fn premultiplied(t: u32) -> [f32; 4] {
    let a = ((t >> 24) as f32 / 128.0).min(1.0);
    let c = |s: u32| ((t >> s) & 0xff) as f32 / 255.0 * a;
    [c(0), c(8), c(16), a]
}

impl Sheet {
    fn from(im: &sor_extract::oim::Image) -> Sheet {
        let px = im
            .texels
            .iter()
            .map(|&t| premultiplied(t))
            .collect();
        Sheet { w: im.width, h: im.height, px }
    }
}

/// One piece: where it is on its sheet and where it goes on the map.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spr {
    pub u: f32,
    pub v: f32,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

pub struct Art {
    pub map: Sheet,
    pub lit: Sheet,
    pub labels: Sheet,
    /// The label sheet enlarged with its names redrawn (crisp text), RGBA8
    /// with the PS2's alpha (`None`: a language not redrawn).
    pub crisp: Option<sor_render::font::HiRes>,
    pub bare: Spr,
    /// Lit buildings by place number (0..14).
    pub lits: Vec<Spr>,
    /// Label pieces by place number (empty when it has none).
    pub names: Vec<Vec<Spr>>,
}

/// The ANM layout: per pattern, its pieces. Header: u16, texture size
/// u16, pattern count u16, sequence count u16; 8 bytes a sequence; per
/// pattern a u32 count then 20-byte pieces (u, v, x, y bytes; u16 high
/// bits: x += (hi & 3) << 8, y += ((hi >> 2) & 3) << 8; u16; w, h i16;
/// 8 bytes, byte 2: bit 0 u += 256, bit 2 v += 256).
pub fn parse_anm(d: &[u8]) -> Option<Vec<Vec<Spr>>> {
    let u16_at = |o: usize| d.get(o..o + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
    let patterns = u16_at(4)? as usize;
    let seqs = u16_at(6)? as usize;
    let mut o = 8 + seqs * 8;
    let mut out = Vec::with_capacity(patterns);
    for _ in 0..patterns {
        let n = u32::from_le_bytes(d.get(o..o + 4)?.try_into().ok()?) as usize;
        o += 4;
        if n > 64 {
            return None;
        }
        let mut p = Vec::with_capacity(n);
        for _ in 0..n {
            let r = d.get(o..o + 20)?;
            o += 20;
            let hi = u16::from_le_bytes([r[4], r[5]]);
            let w = i16::from_le_bytes([r[8], r[9]]);
            let h = i16::from_le_bytes([r[10], r[11]]);
            let u = f32::from(r[0]) + if r[14] & 1 != 0 { 256.0 } else { 0.0 };
            let v = f32::from(r[1]) + if r[14] & 4 != 0 { 256.0 } else { 0.0 };
            let x = f32::from(r[2]) + f32::from((hi & 3) << 8);
            let y = f32::from(r[3]) + f32::from(((hi >> 2) & 3) << 8) - Y0;
            p.push(Spr { u, v, x, y, w: f32::from(w), h: f32::from(h) });
        }
        out.push(p);
    }
    Some(out)
}

fn label_sub(lang: Language) -> u8 {
    match lang {
        Language::English => 1,
        Language::German => 4,
        Language::French => 5,
        Language::Spanish => 6,
        Language::Italian => 7,
    }
}

/// Reads the map from the installed game's data folder.
pub fn load(game: &Path, lang: Language) -> Result<Art, String> {
    let path = game.join("IMAGE0").join(PACK);
    let b = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let parts = sor_extract::pack::link(&b).ok_or("not a LINK pack")?;
    let oims: Vec<_> = parts.iter().filter(|p| p.kind == KIND_OIM && sor_extract::oim::is_oim(&p.data)).collect();
    let anms: Vec<_> = parts.iter().filter(|p| p.kind == KIND_ANM).collect();
    let first = oims.first().ok_or("no map picture")?;
    let pics = sor_extract::oim::decode(&first.data);
    let (map, lit) = match pics.as_slice() {
        [m, l, ..] => (Sheet::from(m), Sheet::from(l)),
        _ => return Err("map pictures missing".into()),
    };
    let want = label_sub(lang);
    let label_part = oims[1..]
        .iter()
        .find(|p| p.sub == want)
        .or_else(|| oims[1..].iter().find(|p| p.sub == 1))
        .ok_or("no label sheet")?;
    let sheets = sor_extract::oim::decode(&label_part.data);
    let label_sheet = sheets.first().ok_or("label sheet empty")?;
    let labels = Sheet::from(label_sheet);
    let crisp = sor_render::font::FontSwap::redraw_picture(label_sheet.id, label_sheet.width, label_sheet.height, &label_sheet.texels);
    let lay = anms.first().and_then(|p| parse_anm(&p.data)).ok_or("map layout missing")?;
    let lab = anms.get(1).and_then(|p| parse_anm(&p.data)).ok_or("label layout missing")?;
    if lay.len() <= MAP_PATTERN || lab.len() < LABEL_BASE + LIT {
        return Err("layouts too short".into());
    }
    let bare = *lay[MAP_PATTERN].first().ok_or("no bare map")?;
    let lits = (0..LIT).map(|i| lay[i].first().copied().unwrap_or(Spr { u: 0.0, v: 0.0, x: 0.0, y: 0.0, w: 0.0, h: 0.0 })).collect();
    // A label is one 144-wide piece; tiny pieces (number 6) are blanks.
    let names = (LABEL_BASE..lab.len()).map(|i| lab[i].iter().copied().filter(|s| s.w >= 32.0).collect()).collect();
    let mut map = map;
    clear_margins(&mut map, &bare);
    tear_ends(&mut map, &bare);
    Ok(Art { map, lit, labels, crisp, bare, lits, names })
}

impl Art {
    /// The crisp picture of the label piece `s`: its pixels and size.
    pub fn crisp_label(&self, s: &Spr) -> Option<Sheet> {
        let c = self.crisp.as_ref()?;
        let k = c.width as f32 / self.labels.w as f32;
        let (u, v, w, h) = ((s.u * k) as u32, (s.v * k) as u32, (s.w * k) as u32, (s.h * k) as u32);
        if u + w > c.width || v + h > c.height {
            return None;
        }
        let row = |y: u32| ((y * c.width + u) as usize..(y * c.width + u + w) as usize);
        Some(Sheet { w, h, px: (v..v + h).flat_map(|y| c.texels[row(y)].iter().map(|&t| premultiplied(t))).collect() })
    }
}

/// The scroll runs off the PS2 screen at the top and bottom, so its art
/// stops in a straight cut there. Shown as a pop-up, those two ends are
/// torn like its sides: a ragged edge a few rows deep, fading out.
fn tear_ends(map: &mut Sheet, bare: &Spr) {
    // Smooth value noise along x, fixed (same tear every time).
    let hash = |i: i32, seed: u32| {
        let mut h = (i as u32).wrapping_mul(0x9e37_79b9) ^ seed.wrapping_mul(0x85eb_ca6b);
        h ^= h >> 15;
        h = h.wrapping_mul(0x2c1b_3c6d);
        h ^= h >> 12;
        (h & 0xffff) as f32 / 65535.0
    };
    let noise = |x: f32, cell: f32, seed: u32| {
        let p = x / cell;
        let (i, f) = (p.floor() as i32, p.fract());
        let f = f * f * (3.0 - 2.0 * f);
        hash(i, seed) * (1.0 - f) + hash(i + 1, seed) * f
    };
    let (u0, v0) = (bare.u.max(0.0) as u32, bare.v.max(0.0) as u32);
    let (u1, v1) = (((bare.u + bare.w) as u32).min(map.w), ((bare.v + bare.h) as u32).min(map.h));
    if v1 <= v0 + 32 {
        return;
    }
    for (seed, top) in [(1u32, true), (2u32, false)] {
        for u in u0..u1 {
            let x = u as f32;
            // Depth of the tear (texels): 3..12, rough at two scales.
            let depth = 3.0 + 6.0 * noise(x, 23.0, seed) + 3.0 * noise(x, 5.0, seed + 10);
            for k in 0..16u32 {
                let v = if top { v0 + k } else { v1 - 1 - k };
                // Alpha 0 inside the tear, 1 past it, 1.5 texels soft.
                let a = ((k as f32 + 0.5 - depth) / 1.5).clamp(0.0, 1.0);
                if a < 1.0 {
                    let p = &mut map.px[(v * map.w + u) as usize];
                    for c in p.iter_mut() {
                        *c *= a;
                    }
                }
            }
        }
    }
}

/// The map is a torn scroll on black: the black each row starts and ends
/// with becomes see-through, so the scene shows round the scroll.
fn clear_margins(map: &mut Sheet, bare: &Spr) {
    let dark = |p: &[f32; 4]| p[0] + p[1] + p[2] < 0.06;
    let (u0, v0) = (bare.u as u32, bare.v as u32);
    let (u1, v1) = ((bare.u + bare.w) as u32, (bare.v + bare.h) as u32);
    for v in v0..v1.min(map.h) {
        let row = (v * map.w) as usize;
        for u in u0..u1.min(map.w) {
            let p = &mut map.px[row + u as usize];
            if !dark(p) {
                break;
            }
            *p = [0.0; 4];
        }
        for u in (u0..u1.min(map.w)).rev() {
            let p = &mut map.px[row + u as usize];
            if !dark(p) {
                break;
            }
            *p = [0.0; 4];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `SOR_GAME_DIR=<game folder>`: the real pack.
    #[test]
    fn reads_the_real_map() {
        let Ok(dir) = std::env::var("SOR_GAME_DIR") else { return };
        let art = load(Path::new(&dir), Language::English).expect("map");
        assert_eq!((art.map.w, art.lit.w, art.labels.w), (512, 256, 512));
        assert_eq!(art.bare, Spr { u: 0.0, v: 0.0, x: 0.0, y: 0.0, w: 512.0, h: 448.0 });
        // Pansa's House: lit building and label.
        assert_eq!(art.lits[12], Spr { u: 0.0, v: 248.0, x: 334.0, y: 228.0, w: 56.0, h: 56.0 });
        assert_eq!(art.names[12], vec![Spr { u: 144.0, v: 344.0, x: 297.0, y: 273.0, w: 144.0, h: 56.0 }]);
        assert!(art.names[6].is_empty());
        let c = art.crisp_label(&art.names[12][0]).expect("a crisp label");
        assert_eq!((c.w, c.h), (720, 280));
        // The black round the scroll is see-through, the scroll is not.
        assert_eq!(art.map.px[100 * 512 + 2][3], 0.0);
        assert_eq!(art.map.px[200 * 512 + 256][3], 1.0);
        // Its straight top and bottom ends are torn: the first rows are
        // see-through, row 20 is whole.
        for u in [60usize, 200, 400] {
            assert_eq!(art.map.px[u][3], 0.0);
            assert_eq!(art.map.px[447 * 512 + u][3], 0.0);
            assert_eq!(art.map.px[20 * 512 + u][3], 1.0);
        }
        assert!(load(Path::new(&dir), Language::Spanish).is_ok());
    }
}
