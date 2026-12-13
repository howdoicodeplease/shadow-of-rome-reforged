//! `pss_play FILE.pss [OUT_DIR] [EVERY]`: demuxes a PSS movie and decodes
//! its video with the platform's libmpeg replacement; writes every EVERY-th
//! picture as a PPM (from the same RGBA32 macroblocks the game receives).

use sor_platform::mpeg::{next_packet, to_macroblocks, Packet, VideoStream};

fn main() {
    let mut a = std::env::args().skip(1);
    let path = a.next().expect("FILE.pss");
    let out = a.next();
    let every: usize = a.next().and_then(|v| v.parse().ok()).unwrap_or(100);
    let data = std::fs::read(&path).expect("read");
    let t = std::time::Instant::now();
    let mut v = VideoStream::new();
    let (mut p, mut audio, mut n) = (0, 0usize, 0usize);
    let mut emit = |pic: filmcraft_mpeg2v::Picture, n: &mut usize| {
        if let Some(dir) = &out {
            if *n % every == 0 {
                let mbs = to_macroblocks(&pic);
                let (w, h) = (pic.width.next_multiple_of(16) as usize, pic.height.next_multiple_of(16) as usize);
                let mbh = h / 16;
                let mut img = format!("P6 {w} {h} 255\n").into_bytes();
                for y in 0..h {
                    for x in 0..w {
                        let mb = (x / 16) * mbh + y / 16;
                        let o = mb * 1024 + ((y % 16) * 16 + x % 16) * 4;
                        img.extend_from_slice(&mbs[o..o + 3]);
                    }
                }
                std::fs::write(format!("{dir}/f{:05}.ppm", *n), img).unwrap();
            }
        }
        if *n == 0 {
            println!("{}x{} {:?} progressive={} fields={}", pic.width, pic.height, pic.info.frame_rate, pic.progressive_frame, pic.field_pictures);
        }
        *n += 1;
    };
    // Feed in 64 KiB chunks, as the game's DMA buffers do.
    loop {
        match next_packet(&data[p..]) {
            Packet::Incomplete | Packet::End => break,
            Packet::Skip(k) | Packet::Junk(k) => p += k,
            Packet::Pes { len, stream_id, payload, .. } => {
                if (0xe0..=0xef).contains(&stream_id) {
                    v.push(&data[p + payload..p + len]);
                    while let Some(pic) = v.next_picture(false) {
                        emit(pic, &mut n);
                    }
                } else {
                    audio += len - payload;
                }
                p += len;
            }
        }
    }
    while let Some(pic) = v.next_picture(true) {
        emit(pic, &mut n);
    }
    println!("pictures {n}, audio bytes {audio}, at_end {}, {:.2?}", v.at_end(), t.elapsed());
}
