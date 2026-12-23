//! The captions of `IMAGE1/0001` through the whole renderer.

use sor_gs::regs::PrivRegs;
use sor_gs::Gs;
use sor_native::items::{Item, MovieFrame, MovieSource, MovieYuv, TargetKey};
use sor_native::frame::Entry;
use sor_native::{NativeFrame, System};
use sor_render::{Renderer, Settings};

/// The game's display of a movie: frame buffer 0, 512x224.
fn display() -> PrivRegs {
    PrivRegs { pmode: 1 | (1 << 5), dispfb: [8 << 9, 0], display: [(511 << 32) | (223 << 44), 0], ..Default::default() }
}

struct Player {
    r: Renderer,
    gs: Gs,
    frame: u64,
}

impl Player {
    fn new(w: u32, h: u32) -> Option<Player> {
        let mut s = Settings::for_display(w, h);
        s.widescreen = true;
        match Renderer::new(s) {
            Ok(r) => Some(Player { r, gs: Gs::new(), frame: 0 }),
            Err(e) => {
                eprintln!("skipping: {e}");
                None
            }
        }
    }

    /// Shows field `n` of movie `index`; the picture as RGBA8 rows.
    fn show(&mut self, index: u16, n: u32, yuv: &MovieYuv) -> (u32, u32, Vec<u8>) {
        self.frame += 1;
        let item = Item::Movie(MovieFrame {
            width: 512,
            height: 160,
            rgba: Vec::new(),
            rect: [0.0, 32.0, 512.0, 192.0],
            target: TargetKey { fbp: 0, fbw: 8, psm: 0, zbuf: None },
            yuv: Some(yuv.clone()),
            source: Some(MovieSource { bank: 1, index, picture: n / 2 + 1, half: (n % 2) as u8 }),
        });
        self.r.add_native(NativeFrame {
            frame: self.frame,
            entries: vec![Entry { system: System::Movie, hook: 0, item }],
            ..Default::default()
        });
        self.gs.mark_native(self.frame, 0);
        let cmds = self.gs.take_commands();
        self.r.execute(&cmds, &self.gs.mem);
        let tex = self.r.present(&display(), &self.gs.mem).expect("display on");
        self.r.read_rgba(&tex)
    }
}

/// A flat grey movie: the caption is the only thing in it, centred, light
/// on a darker halo, and the same field of another movie has none.
#[test]
fn captions_are_drawn_over_the_movie() {
    let Some(mut p) = Player::new(1280, 720) else { return };
    let yuv = MovieYuv { width: 512, height: 160, y: vec![90; 512 * 160], chroma: [256, 80], cb: vec![128; 256 * 80], cr: vec![128; 256 * 80] };
    for _ in 0..32 {
        p.show(1, 460, &yuv); // the frame's scale settles
    }
    let (w, _, plain) = p.show(2, 460, &yuv);
    let (_, _, text) = p.show(1, 460, &yuv);
    let (mut light, mut dark) = (0, 0);
    let (mut x0, mut x1) = (w, 0);
    for (i, (a, b)) in plain.chunks_exact(4).zip(text.chunks_exact(4)).enumerate() {
        let d = i32::from(b[1]) - i32::from(a[1]);
        light += u32::from(d > 60);
        dark += u32::from(d < -30);
        if d > 60 {
            x0 = x0.min(i as u32 % w);
            x1 = x1.max(i as u32 % w);
        }
    }
    assert!(light > 2000 && dark > 2000, "{light} light, {dark} dark");
    assert!(x0 > 20 && x1 + 20 < w && (x0 + x1).abs_diff(w) < w / 25, "{x0}..{x1} of {w}");
}

/// Pictures of the real movie, for looking at: `SOR_MOVIE_ES` = the start of
/// `IMAGE1/0001`'s video stream, `SOR_MOVIE_HD` = a `movies-hd` folder
/// (optional), `SOR_MOVIE_FIELDS` = fields, `SOR_MOVIE_OUT` = a folder for
/// `NNNN.rgba` (`SOR_SHOT_SIZE`, 3840x2160).
#[test]
#[ignore = "needs the game's movie"]
fn shoot() {
    let var = |n: &str| std::env::var(n).ok();
    let es = std::fs::read(var("SOR_MOVIE_ES").expect("SOR_MOVIE_ES")).unwrap();
    let out = std::path::PathBuf::from(var("SOR_MOVIE_OUT").expect("SOR_MOVIE_OUT"));
    let size = var("SOR_SHOT_SIZE").unwrap_or("3840x2160".into());
    let (w, h) = size.split_once('x').map(|(w, h)| (w.parse().unwrap(), h.parse().unwrap())).unwrap();
    let mut want: Vec<u32> = var("SOR_MOVIE_FIELDS").expect("SOR_MOVIE_FIELDS").split(',').map(|v| v.parse().unwrap()).collect();
    want.sort_unstable();
    let mut p = Player::new(w, h).expect("a GPU");
    let hd = var("SOR_MOVIE_HD");
    p.r.set_hd_movies(hd.is_some(), hd.as_ref().map(Into::into));
    let mut v = sor_platform::mpeg::VideoStream::new();
    v.push(&es);
    let mut picture = 0;
    while let Some(pic) = v.next_picture(true) {
        for half in 0..2 {
            let n = picture * 2 + half;
            if !want.contains(&n) {
                continue;
            }
            let field = |d: &[u8], w: u32, h: u32| d[(half * h / 2 * w) as usize..((half + 1) * h / 2 * w) as usize].to_vec();
            let (cw, ch) = (pic.chroma_width(), pic.chroma_height());
            let yuv = MovieYuv {
                width: pic.width,
                height: pic.height / 2,
                y: field(&pic.y, pic.width, pic.height),
                chroma: [cw, ch / 2],
                cb: field(&pic.cb, cw, ch),
                cr: field(&pic.cr, cw, ch),
            };
            // The scale settles, and the HD frame arrives.
            for _ in 0..if hd.is_some() { 32 } else { 2 } {
                p.show(1, n, &yuv);
            }
            let (_, _, px) = p.show(1, n, &yuv);
            std::fs::write(out.join(format!("{n:04}.rgba")), px).unwrap();
        }
        picture += 1;
        if want.last().is_none_or(|&l| picture * 2 > l) {
            break;
        }
    }
}
