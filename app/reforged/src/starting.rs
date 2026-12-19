//! "Starting new game" / "Loading your game": a card shown from the moment
//! the title is left until the game is in.
//!
//! When New Game's difficulty is confirmed (or Continue / a picked save
//! goes ahead), the title spends a while leaving: it draws the game's own
//! old 4:3 backdrop (the PC title only draws its menus), fades, and the
//! first area loads behind a held picture. Seen from the outside, nothing
//! happened, the old main menu flashed up, and then the game appeared. This
//! card covers all of it at once: the window goes dark, the card says what
//! is going on, and no buttons or clicks reach the game until it is in.
//!
//! Shown with the PC title screen only (F1 > Display "Title screen"
//! Modern); with the original title the game looks as it always did.

use std::time::{Duration, Instant};

use sor_machine::Machine;

use crate::ui::{rgb, Canvas, Face, Fonts, Rgba};

use sor_machine::pcsave::{TITLE_STEP_CONTINUE as STEP_CONTINUE, TITLE_STEP_NEW_GAME as STEP_NEW_GAME};

/// Ticks with no title frame before the title counts as gone.
const TITLE_GONE_TICKS: u32 = 6;
/// Never wait longer than this behind the card.
const MAX_WAIT: Duration = Duration::from_secs(60);

const INK: Rgba = rgb(0xf3ecdf, 1.0);
const FAINT: Rgba = rgb(0xbfae92, 0.8);
const GOLD: Rgba = rgb(0xe0b25c, 1.0);

/// The card's size, as shares of the window height (it is centred).
const CARD_W: f32 = 1.2;
const CARD_H: f32 = 0.3;

pub struct StartCard {
    fonts: Fonts,
    run: Option<Run>,
    /// Started and not drawn yet: the host runs no more ticks this frame,
    /// so the card is on screen before the first area's loading starts.
    fresh: bool,
    dirty: bool,
    painted: Option<(u32, u32)>,
}

struct Run {
    what: &'static str,
    since: Instant,
    title_frames: u64,
    title_still: u32,
    dots: u32,
}

/// What ends the wait, each tick.
#[derive(Debug, Clone, Copy)]
struct Wait {
    title_gone: bool,
    shown: bool,
    load_error: bool,
    elapsed: Duration,
}

impl Wait {
    fn done(&self) -> Option<&'static str> {
        if self.load_error {
            Some("the game has a message about the save")
        } else if self.title_gone && self.shown {
            Some("in the game")
        } else if self.elapsed > MAX_WAIT {
            Some("waited too long")
        } else {
            None
        }
    }
}

impl StartCard {
    pub fn new() -> StartCard {
        StartCard { fonts: Fonts::new(), run: None, fresh: false, dirty: true, painted: None }
    }

    /// The card is up.
    pub fn active(&self) -> bool {
        self.run.is_some()
    }

    /// What the card says ("Starting new game"), while up.
    pub fn what(&self) -> Option<&'static str> {
        self.run.as_ref().map(|r| r.what)
    }

    /// Just started, not on screen yet: run no more ticks before drawing.
    pub fn fresh(&self) -> bool {
        self.fresh
    }

    /// Before a tick: starts the card when the title is being left, ends
    /// it once the game is in. True while up (the game's buttons are then
    /// held back).
    pub fn before_frame(&mut self, m: &mut Machine, enabled: bool) -> bool {
        let tf = m.pc_save.title_frames;
        if self.run.is_none() {
            // The leaving step, kept for us (it lasts two ticks, and
            // several ticks can run between two calls here).
            let left = m.pc_save.title_left.take();
            if !enabled {
                return false;
            }
            let what = match left {
                Some(STEP_NEW_GAME) => "Starting new game",
                Some(STEP_CONTINUE) => "Loading your game",
                _ => return false,
            };
            println!("reforged: {what}");
            self.run = Some(Run { what, since: Instant::now(), title_frames: tf, title_still: 0, dots: 0 });
            self.dirty = true;
            self.fresh = true;
            return true;
        }
        let Some(r) = &mut self.run else { return false };
        if tf == r.title_frames {
            r.title_still = r.title_still.saturating_add(1);
        } else {
            r.title_frames = tf;
            r.title_still = 0;
        }
        let dots = (r.since.elapsed().as_millis() / 300) as u32 % 4;
        if dots != r.dots {
            r.dots = dots;
            self.dirty = true;
        }
        let t = sor_machine::transition::travel(m);
        let w = Wait {
            title_gone: r.title_still >= TITLE_GONE_TICKS,
            shown: !t.covered && !t.darkening || t.movie,
            load_error: m.pc_save.load_error,
            elapsed: r.since.elapsed(),
        };
        if let Some(why) = w.done() {
            println!("reforged: {} done ({why}, {} ms)", r.what, r.since.elapsed().as_millis());
            self.run = None;
            self.dirty = true;
            return false;
        }
        true
    }

    /// A new canvas when the card changed: (canvas, x, y), centred in the
    /// window. `None`: unchanged.
    pub fn paint(&mut self, w: u32, h: u32) -> Option<(Canvas, u32, u32)> {
        let key = (w, h);
        if !self.dirty && self.painted == Some(key) {
            return None;
        }
        self.dirty = false;
        self.fresh = false;
        self.painted = Some(key);
        let hf = h as f32;
        let (cw, ch) = ((hf * CARD_W).min(w as f32).ceil() as u32, (hf * CARD_H).ceil() as u32);
        let (x, y) = ((w.saturating_sub(cw)) / 2, (h.saturating_sub(ch)) / 2);
        let mut c = Canvas::new(cw.max(1), ch.max(1));
        let Some(r) = &self.run else { return Some((c, x, y)) };
        let (fw, fh) = (cw as f32, ch as f32);
        let f = &self.fonts;
        let size = fh * 0.2;
        c.text_centred(f, Face::Cinzel, size, fw / 2.0, fh * 0.42, r.what, INK);
        // A thin gold rule under it, and three dots that fill in turn.
        c.rect(fw * 0.35, fh * 0.52, fw * 0.3, (fh * 0.008).max(1.0), [GOLD[0], GOLD[1], GOLD[2], 0.6]);
        let dr = fh * 0.025;
        for i in 0..3u32 {
            let lit = i < r.dots;
            let col = if lit { GOLD } else { [GOLD[0], GOLD[1], GOLD[2], 0.25] };
            c.ellipse(fw / 2.0 + (i as f32 - 1.0) * dr * 4.0, fh * 0.66, dr, dr, col);
        }
        c.text_centred(f, Face::Belleza, fh * 0.09, fw / 2.0, fh * 0.88, "Please wait", FAINT);
        Some((c, x, y))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wait_ends_only_when_the_game_is_in() {
        let w = |title_gone, shown| Wait { title_gone, shown, load_error: false, elapsed: Duration::from_secs(1) };
        assert!(w(false, true).done().is_none());
        assert!(w(true, false).done().is_none());
        assert_eq!(w(true, true).done(), Some("in the game"));
        assert!(Wait { load_error: true, ..w(false, false) }.done().is_some());
        assert!(Wait { elapsed: MAX_WAIT + Duration::from_secs(1), ..w(false, false) }.done().is_some());
    }

    /// `SOR_START_SHOT=FILE`: the card over black, as a PNG.
    #[test]
    fn card_shot() {
        let Some(out) = std::env::var_os("SOR_START_SHOT") else { return };
        let mut s = StartCard::new();
        s.run = Some(Run { what: "Starting new game", since: Instant::now(), title_frames: 0, title_still: 0, dots: 2 });
        let (w, h) = (1920u32, 1080u32);
        let (c, x, y) = s.paint(w, h).unwrap();
        let px = c.straight();
        let mut img = vec![0u8; (w * h * 4) as usize];
        for p in img.chunks_mut(4) {
            p[3] = 255;
        }
        for cy in 0..c.h {
            for cx in 0..c.w {
                let o = ((cy * c.w + cx) * 4) as usize;
                let a = f32::from(px[o + 3]) / 255.0;
                let d = (((y + cy) * w + x + cx) * 4) as usize;
                for i in 0..3 {
                    img[d + i] = (f32::from(px[o + i]) * a) as u8;
                }
            }
        }
        let f = std::fs::File::create(out).unwrap();
        let mut enc = png::Encoder::new(std::io::BufWriter::new(f), w, h);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header().unwrap().write_image_data(&img).unwrap();
    }
}
