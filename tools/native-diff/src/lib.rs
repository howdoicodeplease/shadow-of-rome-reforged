//! Image comparison for the native renderer's verification.
//!
//! Each system is checked by drawing the same frames twice: through the GS
//! path (the reference, today's renderer) and with the system native. This
//! compares the two pictures, writes a heat map, and decides pass/fail by
//! thresholds the plan sets per system.

#![forbid(unsafe_code)]

use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    /// RGBA8 rows.
    pub rgba: Vec<u8>,
}

impl Image {
    pub fn load(path: &Path) -> Result<Image, String> {
        let f = std::fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut dec = png::Decoder::new(std::io::BufReader::new(f));
        dec.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
        let mut r = dec.read_info().map_err(|e| format!("{}: {e}", path.display()))?;
        let mut buf = vec![0; r.output_buffer_size().ok_or("image too large")?];
        let info = r.next_frame(&mut buf).map_err(|e| format!("{}: {e}", path.display()))?;
        buf.truncate(info.buffer_size());
        let rgba = match info.color_type {
            png::ColorType::Rgba => buf,
            png::ColorType::GrayscaleAlpha => buf.chunks(2).flat_map(|p| [p[0], p[0], p[0], p[1]]).collect(),
            c => return Err(format!("{}: unexpected colour type {c:?}", path.display())),
        };
        Ok(Image { width: info.width, height: info.height, rgba })
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        let f = std::fs::File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut enc = png::Encoder::new(std::io::BufWriter::new(f), self.width, self.height);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header()
            .and_then(|mut w| w.write_image_data(&self.rgba))
            .map_err(|e| format!("{}: {e}", path.display()))
    }
}

/// Pass/fail limits. Defaults suit opaque 3D at 1x; the plan lists the
/// values per system.
#[derive(Debug, Clone)]
pub struct Limits {
    /// A pixel "differs" when any RGB channel is off by more than this.
    pub threshold: u8,
    /// Most differing pixels allowed, in percent.
    pub max_over_pct: f64,
    /// Least PSNR allowed (dB, over RGB).
    pub min_psnr: f64,
    /// Compare alpha as well (the target's alpha carries object IDs that
    /// post effects read; compare it when checking raw targets, not the
    /// presented picture).
    pub alpha: bool,
    /// Rectangles to leave out (x, y, w, h), such as the FPS overlay.
    pub ignore: Vec<[u32; 4]>,
}

impl Default for Limits {
    fn default() -> Self {
        Limits { threshold: 8, max_over_pct: 0.5, min_psnr: 35.0, alpha: false, ignore: Vec::new() }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Metrics {
    pub pixels: u64,
    pub max_diff: u8,
    pub mean_diff: f64,
    pub psnr: f64,
    pub over: u64,
    pub over_pct: f64,
    /// Bounding box of differing pixels (x0, y0, x1, y1), if any.
    pub bbox: Option<[u32; 4]>,
}

impl Metrics {
    pub fn pass(&self, l: &Limits) -> bool {
        self.over_pct <= l.max_over_pct && self.psnr >= l.min_psnr
    }
}

fn ignored(l: &Limits, x: u32, y: u32) -> bool {
    l.ignore.iter().any(|r| x >= r[0] && y >= r[1] && x < r[0] + r[2] && y < r[1] + r[3])
}

/// Compares two pictures of the same size. Returns the metrics and a heat
/// map: the reference in dim grey, differing pixels in red (brighter =
/// larger difference), ignored areas in blue.
pub fn compare(reference: &Image, test: &Image, l: &Limits) -> Result<(Metrics, Image), String> {
    if (reference.width, reference.height) != (test.width, test.height) {
        return Err(format!(
            "size differs: {}x{} vs {}x{}",
            reference.width, reference.height, test.width, test.height
        ));
    }
    let (w, h) = (reference.width, reference.height);
    let chans = if l.alpha { 4 } else { 3 };
    let mut heat = vec![0u8; reference.rgba.len()];
    let (mut n, mut over, mut max, mut sum, mut sq) = (0u64, 0u64, 0u8, 0f64, 0f64);
    let mut bbox: Option<[u32; 4]> = None;
    for y in 0..h {
        for x in 0..w {
            let i = ((y * w + x) * 4) as usize;
            let a = &reference.rgba[i..i + 4];
            let b = &test.rgba[i..i + 4];
            if ignored(l, x, y) {
                heat[i..i + 4].copy_from_slice(&[0, 0, 96, 255]);
                continue;
            }
            n += 1;
            let mut d = 0u8;
            for c in 0..chans {
                let e = a[c].abs_diff(b[c]);
                d = d.max(e);
                sum += e as f64;
                sq += (e as f64) * (e as f64);
            }
            max = max.max(d);
            let grey = ((a[0] as u32 + a[1] as u32 + a[2] as u32) / 3 / 3) as u8;
            if d > l.threshold {
                over += 1;
                let bb = bbox.get_or_insert([x, y, x, y]);
                bb[0] = bb[0].min(x);
                bb[1] = bb[1].min(y);
                bb[2] = bb[2].max(x);
                bb[3] = bb[3].max(y);
                heat[i..i + 4].copy_from_slice(&[128u8.saturating_add(d / 2).max(160), grey / 2, grey / 2, 255]);
            } else {
                heat[i..i + 4].copy_from_slice(&[grey, grey, grey, 255]);
            }
        }
    }
    let samples = (n * chans as u64).max(1) as f64;
    let mse = sq / samples;
    let m = Metrics {
        pixels: n,
        max_diff: max,
        mean_diff: sum / samples,
        psnr: if mse == 0.0 { f64::INFINITY } else { 10.0 * (255.0f64 * 255.0 / mse).log10() },
        over,
        over_pct: over as f64 * 100.0 / n.max(1) as f64,
        bbox,
    };
    Ok((m, Image { width: w, height: h, rgba: heat }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn img(w: u32, h: u32, f: impl Fn(u32, u32) -> [u8; 4]) -> Image {
        let mut rgba = Vec::new();
        for y in 0..h {
            for x in 0..w {
                rgba.extend(f(x, y));
            }
        }
        Image { width: w, height: h, rgba }
    }

    #[test]
    fn identical_pictures_pass() {
        let a = img(8, 8, |x, y| [x as u8 * 30, y as u8 * 30, 7, 128]);
        let (m, _) = compare(&a, &a.clone(), &Limits::default()).unwrap();
        assert_eq!(m.over, 0);
        assert!(m.psnr.is_infinite());
        assert!(m.pass(&Limits::default()));
    }

    #[test]
    fn a_blob_fails_and_is_boxed() {
        let a = img(10, 10, |_, _| [100, 100, 100, 255]);
        let b = img(10, 10, |x, y| if (2..4).contains(&x) && (5..7).contains(&y) { [200, 100, 100, 255] } else { [100, 100, 100, 255] });
        let (m, heat) = compare(&a, &b, &Limits::default()).unwrap();
        assert_eq!(m.over, 4);
        assert_eq!(m.bbox, Some([2, 5, 3, 6]));
        assert!(!m.pass(&Limits::default()));
        assert!(heat.rgba[(5 * 10 + 2) * 4] >= 160);
    }

    #[test]
    fn small_noise_and_ignored_areas_pass() {
        let a = img(10, 10, |_, _| [100, 100, 100, 255]);
        let b = img(10, 10, |x, y| if x == 0 && y == 0 { [255, 0, 0, 255] } else { [102, 99, 100, 255] });
        let l = Limits { ignore: vec![[0, 0, 1, 1]], ..Default::default() };
        let (m, _) = compare(&a, &b, &l).unwrap();
        assert_eq!((m.over, m.max_diff, m.pixels), (0, 2, 99));
        assert!(m.pass(&l));
    }

    #[test]
    fn alpha_only_counts_when_asked() {
        let a = img(4, 4, |_, _| [10, 10, 10, 0x80]);
        let b = img(4, 4, |_, _| [10, 10, 10, 0x40]);
        assert_eq!(compare(&a, &b, &Limits::default()).unwrap().0.over, 0);
        let l = Limits { alpha: true, ..Default::default() };
        assert_eq!(compare(&a, &b, &l).unwrap().0.over, 16);
    }

    #[test]
    fn png_round_trip() {
        let a = img(3, 2, |x, y| [x as u8, y as u8, 9, 200]);
        let p = std::env::temp_dir().join(format!("native-diff-{}.png", std::process::id()));
        a.save(&p).unwrap();
        assert_eq!(Image::load(&p).unwrap(), a);
        let _ = std::fs::remove_file(p);
    }
}
