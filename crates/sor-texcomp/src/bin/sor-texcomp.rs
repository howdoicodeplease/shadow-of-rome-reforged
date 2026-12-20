//! `sor-texcomp compare FILE.png...`: BC7 quality per pack file (PSNR of
//! colour and alpha, blocks whose alpha needed the exact-alpha rewrite,
//! sizes). Colour files are read with GS alpha (0x80 opaque) as the game
//! uploads them; `_normal`/`_roughness`/... as they are.

use sor_texcomp::{decode_bc7, encode_levels, Effort, Layer};

fn read_png(p: &str) -> Result<(u32, u32, Vec<u8>), String> {
    let mut d = png::Decoder::new(std::io::BufReader::new(
        std::fs::File::open(p).map_err(|e| e.to_string())?,
    ));
    d.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut r = d.read_info().map_err(|e| e.to_string())?;
    let mut buf = vec![0; r.output_buffer_size().ok_or("size")?];
    let i = r.next_frame(&mut buf).map_err(|e| e.to_string())?;
    let n = (i.width * i.height) as usize;
    let ch = buf[..i.buffer_size()].len() / n;
    let mut out = Vec::with_capacity(n * 4);
    for px in buf[..i.buffer_size()].chunks(ch) {
        match ch {
            4 => out.extend_from_slice(px),
            3 => out.extend_from_slice(&[px[0], px[1], px[2], 255]),
            2 => out.extend_from_slice(&[px[0], px[0], px[0], px[1]]),
            _ => out.extend_from_slice(&[px[0], px[0], px[0], 255]),
        }
    }
    Ok((i.width, i.height, out))
}

fn psnr(a: &[u8], b: &[u8], chans: &[usize]) -> f64 {
    let (mut se, mut n) = (0f64, 0f64);
    for (x, y) in a.chunks(4).zip(b.chunks(4)) {
        for &c in chans {
            se += (x[c] as f64 - y[c] as f64).powi(2);
            n += 1.0;
        }
    }
    10.0 * (65025.0 / (se / n).max(1e-9)).log10()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("compare") => {
            for p in &args[1..] {
                let Ok((w, h, mut rgba)) = read_png(p).inspect_err(|e| eprintln!("{p}: {e}"))
                else {
                    continue;
                };
                let name = std::path::Path::new(p)
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("");
                let layer = if name.len() == 16 {
                    Layer::Colour
                } else if name.ends_with("_normal") {
                    Layer::Normal
                } else {
                    Layer::Rmas
                };
                if layer == Layer::Colour {
                    for px in rgba.chunks_mut(4) {
                        px[3] = ((px[3] as u32 * 128 + 127) / 255) as u8;
                    }
                }
                if !sor_texcomp::eligible(w, h) {
                    println!("{name} {w}x{h}: not compressed (size)");
                    continue;
                }
                let before = sor_texcomp::STATS
                    .alpha_fixed
                    .load(std::sync::atomic::Ordering::Relaxed);
                for effort in [Effort::Fast, Effort::Best] {
                    let t = std::time::Instant::now();
                    let c = encode_levels(&[(w, h, rgba.clone())], layer, effort);
                    let back = decode_bc7(w, h, &c.levels[0].2);
                    let alpha_off = rgba
                        .chunks(4)
                        .zip(back.chunks(4))
                        .filter(|(a, b)| a[3] != b[3])
                        .count();
                    println!(
                        "{name} {w}x{h} {layer:?} {effort:?}: rgb {:.1} dB, alpha {:.1} dB ({alpha_off} texels differ), {:.0} ms, {} KB vs {} KB rgba",
                        psnr(&rgba, &back, &[0, 1, 2]),
                        psnr(&rgba, &back, &[3]),
                        t.elapsed().as_secs_f64() * 1e3,
                        c.bytes() / 1024,
                        rgba.len() / 1024
                    );
                }
                let fixed = sor_texcomp::STATS
                    .alpha_fixed
                    .load(std::sync::atomic::Ordering::Relaxed)
                    - before;
                if fixed > 0 {
                    println!(
                        "  exact-alpha blocks: {} of {}",
                        fixed / 2,
                        (w / 4) * (h / 4)
                    );
                }
            }
        }
        _ => eprintln!("usage: sor-texcomp compare FILE.png..."),
    }
}
