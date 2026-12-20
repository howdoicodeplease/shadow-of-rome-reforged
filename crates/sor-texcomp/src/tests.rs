use super::*;

fn box_mips(w: u32, h: u32, rgba: &[u8], mips: bool) -> Vec<(u32, u32, Vec<u8>)> {
    let mut out = vec![(w, h, rgba.to_vec())];
    if !mips {
        return out;
    }
    while out.last().is_some_and(|l| l.0 > 1 || l.1 > 1) {
        let (lw, lh, src) = out.last().unwrap().clone();
        let (nw, nh) = ((lw / 2).max(1), (lh / 2).max(1));
        let mut d = Vec::new();
        for y in 0..nh {
            for x in 0..nw {
                for c in 0..4 {
                    let mut a = 0u32;
                    for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                        let (sx, sy) = ((x * 2 + dx).min(lw - 1), (y * 2 + dy).min(lh - 1));
                        a += src[((sy * lw + sx) * 4 + c) as usize] as u32;
                    }
                    d.push(((a + 2) / 4) as u8);
                }
            }
        }
        out.push((nw, nh, d));
    }
    out
}

fn picture(w: u32, h: u32) -> Vec<u8> {
    (0..w * h)
        .flat_map(|i| {
            let (x, y) = (i % w, i / w);
            [
                (x * 255 / w) as u8,
                (y * 255 / h) as u8,
                ((x ^ y) & 0xff) as u8,
                [0x80, 0x00, 0x40, 0x80][((x / 8 + y / 8) % 4) as usize],
            ]
        })
        .collect()
}

fn psnr(a: &[u8], b: &[u8]) -> f64 {
    let se: f64 = a
        .iter()
        .zip(b)
        .map(|(&x, &y)| (x as f64 - y as f64).powi(2))
        .sum();
    10.0 * (255.0f64 * 255.0 / (se / a.len() as f64).max(1e-9)).log10()
}

#[test]
fn encodes_every_mip_and_decodes_close() {
    let (w, h) = (64, 32);
    let rgba = picture(w, h);
    let c = encode(w, h, &rgba, true, box_mips, Layer::Colour, Effort::Fast);
    assert_eq!(c.levels.len(), 7, "64x32 down to 1x1");
    for (lw, lh, b) in &c.levels {
        assert_eq!(
            b.len(),
            (lw.div_ceil(4) * lh.div_ceil(4)) as usize * BLOCK,
            "{lw}x{lh}"
        );
    }
    let back = decode_bc7(w, h, &c.levels[0].2);
    let p = psnr(&rgba, &back);
    assert!(p > 38.0, "level 0 psnr {p:.1}");
    // Opaque (0x80) and clear (0) texels stay exact (alpha tests compare
    // them); others within a few steps.
    for (a, b) in rgba.chunks(4).zip(back.chunks(4)) {
        if a[3] == 0x80 || a[3] == 0 {
            assert_eq!(a[3], b[3], "opaque / clear alpha kept exactly");
        }
        assert!((a[3] as i32 - b[3] as i32).abs() <= 3);
    }
    // 1x1 level: one block, the colour of the whole picture.
    let last = decode_bc7(1, 1, &c.levels[6].2);
    let want = &box_mips(w, h, &rgba, true)[6].2;
    assert!(
        last.iter()
            .zip(want)
            .all(|(&a, &b)| (a as i32 - b as i32).abs() <= 2),
        "{last:?} vs {want:?}"
    );
}

#[test]
fn file_round_trip_and_damage() {
    let c = encode(
        16,
        8,
        &picture(16, 8),
        true,
        box_mips,
        Layer::Rmas,
        Effort::Best,
    );
    let f = to_file(&c);
    assert_eq!(from_file(&f).as_ref(), Some(&c));
    assert!(from_file(&f[..f.len() - 3]).is_none(), "cut short");
    let mut bad = f.clone();
    bad[0] = b'X';
    assert!(from_file(&bad).is_none(), "wrong magic");
}

#[test]
fn keys_follow_texels_size_and_layer() {
    let a = picture(32, 32);
    let mut b = a.clone();
    b[100] ^= 1;
    let k = key(Layer::Colour, 32, 32, &a, true);
    assert_eq!(k, key(Layer::Colour, 32, 32, &a, true));
    assert_ne!(k, key(Layer::Colour, 32, 32, &b, true));
    assert_ne!(k, key(Layer::Normal, 32, 32, &a, true));
    assert_ne!(k, key(Layer::Colour, 32, 32, &a, false));
    assert_ne!(k, key(Layer::Colour, 64, 16, &a, true));
    assert!(eligible(256, 128) && !eligible(250, 128) && !eligible(16, 16));
}

/// The whole in-game path: a miss queues, the encoder thread fills the
/// cache, `finished` names it, the next lookup reads it back. One test so
/// the cache folder (a process-wide setting) is set before first use.
#[test]
fn lookup_queues_then_reads_the_cache() {
    let dir = std::env::temp_dir().join(format!("sor-texcomp-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::env::set_var("SOR_TEXCACHE_DIR", &dir);
    let rgba = picture(64, 64);
    let (k, first) = lookup(Layer::Colour, 64, 64, &rgba, true, box_mips);
    assert!(first.is_none(), "nothing cached yet");
    let t = std::time::Instant::now();
    let (mut done, mut cursor) = (Vec::new(), 0);
    while !done.contains(&k) {
        assert!(t.elapsed().as_secs() < 60, "encoder never finished");
        std::thread::sleep(std::time::Duration::from_millis(10));
        done.extend(finished_since(&mut cursor));
    }
    let (k2, second) = lookup(Layer::Colour, 64, 64, &rgba, true, box_mips);
    assert_eq!(k, k2);
    let c = second.expect("cached now");
    assert_eq!((c.width, c.height, c.levels.len()), (64, 64, 7));
    assert!(file_of(&dir, k).exists());
    assert_eq!(cache_size().0, 1);
    // A fresh index (next game start) finds it on disk.
    let ix = Index::load(dir.clone());
    assert!(ix.have.contains_key(&k));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn eviction_keeps_newest() {
    let dir = std::env::temp_dir().join(format!("sor-texcomp-evict-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut ix = Index {
        dir: dir.clone(),
        have: HashMap::new(),
        total: 0,
        order: 0,
    };
    for k in 0..10u64 {
        ix.order += 1;
        ix.have.insert(k, (100, ix.order));
        ix.total += 100;
    }
    ix.evict(500);
    assert!(ix.total <= 450, "{}", ix.total);
    assert!(ix.have.contains_key(&9) && !ix.have.contains_key(&0));
}
