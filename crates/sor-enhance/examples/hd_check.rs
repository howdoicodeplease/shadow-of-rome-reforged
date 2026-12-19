//! `hd_check MOVIES_HD_DIR ORIGINAL.pss BANK INDEX`: decodes the HD pack and
//! checks frame k against the original's field k (and its neighbours).
use sor_platform::hdmovie::{fields_rgb, HdPack};
use sor_platform::mpeg::{next_packet, Packet, VideoStream};
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let pack = HdPack::open(a[0].as_ref()).expect("pack");
    let (bank, index): (u8, u16) = (a[2].parse().unwrap(), a[3].parse().unwrap());
    let data = std::fs::read(&a[1]).unwrap();
    let mut fields: Vec<Vec<u8>> = Vec::new();
    let mut v = VideoStream::new();
    let mut p = 0;
    loop {
        match next_packet(&data[p..]) {
            Packet::Incomplete | Packet::End => break,
            Packet::Skip(k) | Packet::Junk(k) => p += k,
            Packet::Pes { len, stream_id, payload, .. } => {
                if (0xe0..=0xef).contains(&stream_id) { v.push(&data[p + payload..p + len]); }
                p += len;
                while let Some(pic) = v.next_picture(false) { fields.extend(fields_rgb(&pic)); }
            }
        }
    }
    while let Some(pic) = v.next_picture(true) { fields.extend(fields_rgb(&pic)); }
    let e = pack.entry(bank, index).unwrap().clone();
    println!("original fields {}, HD frames {} at {}x{}", fields.len(), e.frames, e.width, e.height);
    let mut m = pack.movie(bank, index).unwrap();
    let t = std::time::Instant::now();
    let mut n_dec = 0;
    for k in [0u32, 1, 2, 57, 58, 120, e.frames - 2, e.frames - 1] {
        let f = m.frame_blocking(k).expect("frame").clone();
        let rgba = f.rgba();
        n_dec = k;
        // HD -> 512x160 by box average, against fields k-1, k, k+1.
        let (w, h) = (f.width as usize, f.height as usize);
        let small = |x: usize, y: usize, c: usize| {
            let (x0, x1, y0, y1) = (x * w / 512, (x + 1) * w / 512, y * h / 160, (y + 1) * h / 160);
            let mut s = 0u32; let mut n = 0;
            for yy in y0..y1 { for xx in x0..x1 { s += rgba[(yy * w + xx) * 4 + c] as u32; n += 1; } }
            s / n
        };
        let mut row = format!("frame {k:4}:");
        for d in [-1i64, 0, 1] {
            let j = k as i64 + d;
            if j < 0 || j as usize >= fields.len() { row += "      -"; continue; }
            let fld = &fields[j as usize];
            let mut diff = 0u64;
            for y in (0..160).step_by(4) { for x in (0..512).step_by(4) { for c in 0..3 {
                diff += (small(x, y, c) as i64 - fld[(y * 512 + x) * 3 + c] as i64).unsigned_abs();
            }}}
            row += &format!(" {:6.2}", diff as f64 / (40.0 * 128.0 * 3.0));
        }
        println!("{row}   (mean abs diff vs fields k-1, k, k+1)");
    }
    println!("decoded up to frame {n_dec} in {:?}", t.elapsed());
}
