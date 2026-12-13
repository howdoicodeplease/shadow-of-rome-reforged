//! `OIM3` images (the game's texture files) decoded the way the GS reads
//! them, so each texture's id matches the id the running game gives it
//! (`sor_gs::tex::content_hash` of the decoded RGBA texels).

use sor_gs::tex::{content_hash, Texture};

/// One picture of an `OIM3` file with one of its palettes applied.
#[derive(Debug, Clone)]
pub struct Image {
    /// Picture number in the file.
    pub pix: usize,
    /// Palette number (0 for most; T4 pictures can have several).
    pub palette: usize,
    /// GS pixel format (0x13 T8, 0x14 T4, 0x00 CT32, ...).
    pub psm: u8,
    pub width: u32,
    pub height: u32,
    /// RGBA8 as the GS decodes it (alpha 0..=0x80 raw), R in the low byte.
    pub texels: Vec<u32>,
    /// The texture-pack id: `content_hash` of the texels.
    pub id: u64,
}

fn u32_at(b: &[u8], o: usize) -> Option<u32> {
    b.get(o..o + 4).map(|x| u32::from_le_bytes(x.try_into().unwrap()))
}

/// True if `b` starts with an `OIM3` header.
pub fn is_oim(b: &[u8]) -> bool {
    b.len() >= 16 && &b[..3] == b"OIM"
}

struct Pix {
    ofs: usize,
    size: usize,
    w: u32,
    h: u32,
    psm: u8,
    clut: usize,
}

struct Clut {
    ofs: usize,
    entries: usize,
    count: usize,
}

/// Every picture x palette in an `OIM3` file.
pub fn decode(b: &[u8]) -> Vec<Image> {
    let mut out = Vec::new();
    if !is_oim(b) {
        return out;
    }
    let npix = b[0xb] as usize;
    let nclut = b[0xc] as usize;
    let mut pixs = Vec::new();
    for i in 0..npix {
        let o = 16 + i * 16;
        let (Some(ofs), Some(size)) = (u32_at(b, o), u32_at(b, o + 4)) else { break };
        pixs.push(Pix {
            ofs: ofs as usize,
            size: size as usize,
            w: 1u32 << b[o + 8].min(11),
            h: 1u32 << b[o + 9].min(11),
            psm: b[o + 10],
            clut: b[o + 12] as usize,
        });
    }
    let mut cluts = Vec::new();
    for i in 0..nclut {
        let o = 16 + npix * 16 + i * 16;
        let Some(ofs) = u32_at(b, o) else { break };
        cluts.push(Clut {
            ofs: ofs as usize,
            entries: 1usize << b.get(o + 8).copied().unwrap_or(0).min(8),
            count: b.get(o + 9).copied().unwrap_or(1).max(1) as usize,
        });
    }
    for (n, p) in pixs.iter().enumerate() {
        let Some(data) = b.get(p.ofs..p.ofs + p.size) else { continue };
        let texels_n = (p.w * p.h) as usize;
        let idx: Vec<u8> = match p.psm {
            // T8, T8H
            0x13 | 0x1b => data.iter().copied().take(texels_n).collect(),
            // T4, T4HL, T4HH: low nibble first
            0x14 | 0x24 | 0x2c => data.iter().flat_map(|&v| [v & 15, v >> 4]).take(texels_n).collect(),
            _ => Vec::new(),
        };
        let direct = match p.psm {
            0x00 => Some(data.chunks_exact(4).map(|c| u32::from_le_bytes(c.try_into().unwrap())).collect::<Vec<_>>()),
            0x01 => Some(
                data.chunks_exact(3)
                    .map(|c| u32::from(c[0]) | u32::from(c[1]) << 8 | u32::from(c[2]) << 16 | 0x80 << 24)
                    .collect(),
            ),
            0x02 | 0x0a => Some(
                data.chunks_exact(2)
                    .map(|c| sor_gs::tex::expand16(u32::from(u16::from_le_bytes([c[0], c[1]])), sor_gs::regs::Texa(0x80u64 << 32)))
                    .collect(),
            ),
            _ => None,
        };
        let mut push = |palette: usize, texels: Vec<u32>| {
            if texels.len() != texels_n {
                return;
            }
            let t = Texture { id: 0, width: p.w, height: p.h, texels, tex0: sor_gs::regs::Tex0(0) };
            let id = content_hash(&t);
            out.push(Image { pix: n, palette, psm: p.psm, width: p.w, height: p.h, texels: t.texels, id });
        };
        if let Some(t) = direct {
            push(0, t);
            continue;
        }
        if idx.len() != texels_n {
            continue;
        }
        let Some(c) = cluts.get(p.clut) else { continue };
        let eight = matches!(p.psm, 0x13 | 0x1b);
        let per = if eight { 256 } else { 16 };
        // A T8 palette is one 16x16 block; a T4 palette group holds
        // `count` 16-colour palettes.
        let count = if eight { (c.entries * c.count / 256).max(1) } else { (c.entries * c.count / 16).max(1) };
        for k in 0..count {
            let base = c.ofs + k * per * 4;
            let Some(raw) = b.get(base..base + per * 4) else { break };
            let raw: Vec<u32> = raw.chunks_exact(4).map(|x| u32::from_le_bytes(x.try_into().unwrap())).collect();
            let pal: Vec<u32> = if eight {
                // CSM1: the GS reads palette index bits 3 and 4 swapped.
                (0..256).map(|i| raw[(i & 0xe7) | ((i & 0x08) << 1) | ((i & 0x10) >> 1)]).collect()
            } else {
                raw
            };
            push(k, idx.iter().map(|&i| pal[i as usize]).collect());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A one-picture OIM: header, PIX_HEADER, CLUT_HEADER, pixels, palette.
    fn oim(psm: u8, w: u8, h: u8, pixels: &[u8], clut_w: u8, palette: &[u32]) -> Vec<u8> {
        let pix_ofs = 48u32;
        let clut_ofs = pix_ofs + pixels.len() as u32;
        let mut b = b"OIM3".to_vec();
        b.extend_from_slice(&[0; 4]);
        b.extend_from_slice(&[0, 0, 0, 1, 1, 0, 0, 0]);
        b.extend_from_slice(&pix_ofs.to_le_bytes());
        b.extend_from_slice(&(pixels.len() as u32).to_le_bytes());
        b.extend_from_slice(&[w, h, psm, 0, 0, 0, 0, 0]);
        b.extend_from_slice(&clut_ofs.to_le_bytes());
        b.extend_from_slice(&((palette.len() * 4) as u32).to_le_bytes());
        b.extend_from_slice(&[clut_w, 1, 0, 0, 0, 0, 0, 0]);
        b.extend_from_slice(pixels);
        for c in palette {
            b.extend_from_slice(&c.to_le_bytes());
        }
        b
    }

    #[test]
    fn t4_low_nibble_first() {
        let pal: Vec<u32> = (0..16).map(|i| 0x8000_0000 | i).collect();
        let img = decode(&oim(0x14, 1, 0, &[0x21], 4, &pal));
        assert_eq!(img[0].texels, vec![0x8000_0001, 0x8000_0002]);
    }

    #[test]
    fn t8_palette_bits_3_and_4_swapped() {
        let pal: Vec<u32> = (0..256).map(|i| i as u32).collect();
        // Index 8 reads palette entry 16, 16 reads 8 (CSM1).
        let img = decode(&oim(0x13, 2, 0, &[8, 16, 7, 24], 8, &pal));
        assert_eq!(img[0].texels, vec![16, 8, 7, 24]);
        let t = Texture { id: 0, width: 4, height: 1, texels: vec![16, 8, 7, 24], tex0: sor_gs::regs::Tex0(0) };
        assert_eq!(img[0].id, content_hash(&t));
    }
}
