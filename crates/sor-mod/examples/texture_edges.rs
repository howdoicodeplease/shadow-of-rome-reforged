//! Checks the texture edge repair on real files: prints how cleanly an
//! upscale repeats before and after (`sor_mod::edges`) and writes a 2x2
//! repeat of the result's corner for a look.
//!
//! cargo run -p sor-mod --example texture_edges -- ORIGINAL.png UPSCALE.png OUT.png

use sor_mod::edges::{anchor_colour_edges, edge_mode, seam_ratio};
use sor_mod::texpack::{decode_png, encode_png};

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let [orig, rep, out] = &a[..] else {
        eprintln!("usage: texture_edges ORIGINAL.png UPSCALE.png OUT.png");
        std::process::exit(2);
    };
    let (ow, oh, o) = decode_png(orig.as_ref()).expect("original");
    let (rw, rh, mut r) = decode_png(rep.as_ref()).expect("upscale");
    let (ow, oh, rw, rh) = (ow as usize, oh as usize, rw as usize, rh as usize);
    let s = rw / ow.max(1);
    println!("original repeats: x {:.2} y {:.2}", seam_ratio(&o, ow, oh, false), seam_ratio(&o, ow, oh, true));
    println!("upscale before:   x {:.2} y {:.2}", seam_ratio(&r, rw, rh, false), seam_ratio(&r, rw, rh, true));
    println!("modes: x {:?} y {:?}", edge_mode(&o, ow, oh, &r, rw, rh, s, false), edge_mode(&o, ow, oh, &r, rw, rh, s, true));
    anchor_colour_edges(&mut r, rw, rh, &o, ow, oh);
    println!("upscale after:    x {:.2} y {:.2}", seam_ratio(&r, rw, rh, false), seam_ratio(&r, rw, rh, true));
    // 2x2 repeat, the middle half (the corner where four copies meet).
    let (cw, ch) = (rw, rh);
    let mut tile = vec![0u32; cw * ch];
    for y in 0..ch {
        for x in 0..cw {
            tile[y * cw + x] = r[((y + rh / 2) % rh) * rw + (x + rw / 2) % rw];
        }
    }
    encode_png(out.as_ref(), cw as u32, ch as u32, &tile).expect("write");
}
