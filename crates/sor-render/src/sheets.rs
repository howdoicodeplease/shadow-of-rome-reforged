//! The PC copies of the game's 2D sheets (text, button icons, HUD art,
//! item pictures) in video memory.
//!
//! Such a copy is large (2048x2048 and up, 21 MB with its smaller levels).
//! It used to be sent whole in the picture that first drew it, with its
//! smaller levels worked out on the render thread, and that picture came
//! late. Now the smaller levels are made with the copy, on its worker
//! thread, and a big copy goes to video memory a part a picture, the game's
//! own sheet drawn meanwhile. `SOR_SHEET_PARTS=0`: the old way. (How long
//! copies stay in video memory: `sheet_keep` in lib.rs.)

use std::sync::{Arc, OnceLock};

use crate::font::HiRes;

/// Copies with this many pixels or more are sent in parts.
pub(crate) const BIG: u32 = 1 << 20;
/// Pixels sent in one picture (4 MB: a 2048x2048 copy takes six).
const PART: usize = 1024 * 1024;

/// `SOR_SHEET_PARTS=0`: sheets are sent whole.
pub(crate) fn parts_on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_SHEET_PARTS").as_deref() != Ok("0"))
}

/// A copy's smaller levels (level 1 first), made once.
#[derive(Debug, Default)]
pub struct Levels(OnceLock<Vec<Level>>);

#[derive(Debug)]
pub(crate) struct Level {
    pub width: u32,
    pub height: u32,
    pub texels: Vec<u32>,
}

impl HiRes {
    /// The smaller levels, down to one pixel.
    pub(crate) fn levels(&self) -> &[Level] {
        self.levels.0.get_or_init(|| {
            let mut out: Vec<Level> = Vec::new();
            for _ in 1..level_count(self.width, self.height) {
                let (width, height, texels) = match out.last() {
                    None => crate::downsample(self.width, self.height, &self.texels),
                    Some(l) => crate::downsample(l.width, l.height, &l.texels),
                };
                out.push(Level { width, height, texels });
            }
            out
        })
    }
}

fn level_count(w: u32, h: u32) -> u32 {
    32 - w.max(h).max(1).leading_zeros()
}

/// What a worker thread makes for the render thread ([`crate::font::Made`]).
pub(crate) trait Made2d {
    /// Does the work the render thread would do at the first use.
    fn finish(&self);
}

impl Made2d for HiRes {
    fn finish(&self) {
        if parts_on() {
            self.levels();
        }
    }
}

/// The next rows to send: `rows` of level `level` from row `y`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Rows {
    level: u32,
    y: u32,
    rows: u32,
}

/// The rows of one picture's part, from `at` (level, row) on, for a copy
/// of `levels` levels; and where the next part starts (`None`: all sent).
fn part(size: (u32, u32), levels: u32, at: (u32, u32), room: usize) -> (Vec<Rows>, Option<(u32, u32)>) {
    let (mut level, mut y) = at;
    let mut left = room;
    let mut out = Vec::new();
    while level < levels {
        let (w, h) = ((size.0 >> level).max(1), (size.1 >> level).max(1));
        let fit = ((left / w as usize) as u32).min(h - y);
        // At least a row a picture, however wide.
        let rows = if out.is_empty() { fit.max(1) } else { fit };
        if rows == 0 {
            return (out, Some((level, y)));
        }
        out.push(Rows { level, y, rows });
        left = left.saturating_sub(rows as usize * w as usize);
        y += rows;
        if y == h {
            (level, y) = (level + 1, 0);
        }
    }
    (out, None)
}

/// A big copy on its way to video memory.
pub(crate) struct Sending {
    pub id: u64,
    pub tex: gpu::Texture,
    levels: u32,
    at: (u32, u32),
    /// The picture that sent its last part.
    pub frame: u64,
}

impl Sending {
    pub(crate) fn new(device: &gpu::Device, h: &HiRes, mips: bool, frame: u64) -> Self {
        let levels = if mips { level_count(h.width, h.height) } else { 1 };
        let tex = device.create_texture(&gpu::TextureDescriptor {
            label: Some("gs sheet"),
            size: gpu::Extent3d { width: h.width, height: h.height, depth_or_array_layers: 1 },
            mip_level_count: levels,
            sample_count: 1,
            dimension: gpu::TextureDimension::D2,
            format: gpu::TextureFormat::Rgba8Unorm,
            usage: gpu::TextureUsages::TEXTURE_BINDING | gpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        Sending { id: h.id, tex, levels, at: (0, 0), frame }
    }

    /// Sends the next part; whether that was the last. `whole`: everything
    /// left.
    pub(crate) fn step(&mut self, queue: &gpu::Queue, h: &HiRes, whole: bool) -> bool {
        let (rows, next) = part((h.width, h.height), self.levels, self.at, if whole { usize::MAX } else { PART });
        for r in rows {
            let (w, texels) = match r.level {
                0 => (h.width, &h.texels),
                n => {
                    let l = &h.levels()[n as usize - 1];
                    (l.width, &l.texels)
                }
            };
            let from = r.y as usize * w as usize;
            queue.write_texture(
                gpu::TexelCopyTextureInfo {
                    texture: &self.tex,
                    mip_level: r.level,
                    origin: gpu::Origin3d { x: 0, y: r.y, z: 0 },
                    aspect: gpu::TextureAspect::All,
                },
                bytemuck::cast_slice(&texels[from..from + r.rows as usize * w as usize]),
                gpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(w * 4), rows_per_image: Some(r.rows) },
                gpu::Extent3d { width: w, height: r.rows, depth_or_array_layers: 1 },
            );
        }
        match next {
            Some(at) => {
                self.at = at;
                false
            }
            None => true,
        }
    }
}

/// A worker's result, finished there and shared.
pub(crate) fn shared<T: Made2d>(t: T) -> Arc<T> {
    t.finish();
    Arc::new(t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts_cover_every_row_of_every_level_once() {
        for (w, h, room) in [(2048u32, 2048u32, PART), (4096, 480, PART), (1024, 1024, 700), (8, 3, 5), (2048, 1024, usize::MAX)] {
            let n = level_count(w, h);
            let mut seen: Vec<Vec<u8>> = (0..n).map(|l| vec![0; (h >> l).max(1) as usize]).collect();
            let (mut at, mut parts) = ((0, 0), 0);
            loop {
                let (rows, next) = part((w, h), n, at, room);
                assert!(!rows.is_empty());
                let px: usize = rows.iter().map(|r| r.rows as usize * (w >> r.level).max(1) as usize).sum();
                assert!(px <= room || rows.len() == 1 && rows[0].rows == 1, "{w}x{h}: {px}");
                for r in rows {
                    for y in r.y..r.y + r.rows {
                        seen[r.level as usize][y as usize] += 1;
                    }
                }
                parts += 1;
                match next {
                    Some(a) => at = a,
                    None => break,
                }
            }
            assert!(seen.iter().flatten().all(|&c| c == 1));
            assert!(room == usize::MAX || parts > 1);
        }
    }

    #[test]
    fn levels_match_the_ones_made_at_upload() {
        let texels: Vec<u32> = (0..64 * 16u32).map(|i| i.wrapping_mul(0x9e37_79b1)).collect();
        let h = HiRes { id: 1, width: 64, height: 16, texels: texels.clone(), levels: Default::default() };
        let (mut w, mut hh, mut level) = (64, 16, texels);
        assert_eq!(h.levels().len(), 6);
        for l in h.levels() {
            (w, hh, level) = crate::downsample(w, hh, &level);
            assert_eq!((l.width, l.height, &l.texels), (w, hh, &level));
        }
        assert_eq!((w, hh), (1, 1));
    }
}
