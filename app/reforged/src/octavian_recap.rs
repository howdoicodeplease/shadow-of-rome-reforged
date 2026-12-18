//! The recap card shown after a skipped Octavianus mission (F1 > General >
//! Octavianus missions, `sor_machine::octavian`).
//!
//! A 16:9 card centred over the game picture, painted on the same software
//! canvas as the PC menus: the mission's name, what Octavianus saw and
//! learned in it, and a prompt to go on. The game waits while it is up, as
//! it does under the settings menu. Confirm, Start, Enter, Space or Esc
//! closes it (after a short moment, so a held button does not skip it).

use std::time::{Duration, Instant};

use sor_machine::octavian::Mission;

use crate::ui::{rgb, Canvas, Face, Fonts, Rgba};

const HEAD: Rgba = rgb(0xf3e7cd, 1.0);
const BODY: Rgba = rgb(0xe9dcc2, 1.0);
const NOTE: Rgba = rgb(0xb49d7e, 1.0);
const RULE: Rgba = rgb(0xb49d7e, 0.7);
const SHADOW: Rgba = [0.0, 0.0, 0.0, 0.75];

/// How long the card ignores input once shown.
const ARM: Duration = Duration::from_millis(700);

pub struct Recap {
    fonts: Fonts,
    shown: Option<(&'static Mission, Instant)>,
    dirty: bool,
    painted: Option<(u32, u32)>,
}

impl Recap {
    pub fn new() -> Recap {
        Recap { fonts: Fonts::new(), shown: None, dirty: false, painted: None }
    }

    pub fn active(&self) -> bool {
        self.shown.is_some()
    }

    pub fn show(&mut self, m: &'static Mission) {
        println!("reforged: Octavianus mission skipped: {} (recap shown)", m.id);
        self.shown = Some((m, Instant::now()));
        self.dirty = true;
    }

    /// A confirm press: closes the card once it has been up a moment.
    /// Returns true when it closed.
    pub fn confirm(&mut self) -> bool {
        match self.shown {
            Some((_, t)) if t.elapsed() >= ARM => {
                self.shown = None;
                self.dirty = true;
                true
            }
            _ => false,
        }
    }

    pub fn needs_paint(&self, w: u32, h: u32) -> bool {
        self.dirty || self.painted != Some((w, h))
    }

    /// Paints the card for a `w` x `h` window: the canvas and its top-left
    /// corner. The card is 16:9 at most 70% of the window's height.
    pub fn paint(&mut self, w: u32, h: u32, prompt: &str) -> Option<(Canvas, u32, u32)> {
        self.dirty = false;
        self.painted = Some((w, h));
        let (m, _) = self.shown?;
        let (ww, wh) = (w as f32, h as f32);
        let ch = (wh * 0.7).min(ww * 0.9 * 9.0 / 16.0).max(180.0);
        let cw = ch * 16.0 / 9.0;
        let mut c = Canvas::new(cw.ceil() as u32, ch.ceil() as u32);
        let f = &self.fonts;
        // Parchment-dark panel with a thin gold frame.
        c.rrect(0.0, 0.0, cw, ch, ch * 0.02, [0.07, 0.05, 0.035, 0.92]);
        c.rrect_line(ch * 0.015, ch * 0.015, cw - ch * 0.03, ch - ch * 0.03, ch * 0.015, (ch * 0.003).max(1.0), RULE);
        let pad = cw * 0.07;
        let shadowed = |c: &mut Canvas, face: Face, size: f32, x: f32, y: f32, t: &str, col: Rgba| {
            let o = (size * 0.06).max(1.0);
            c.text(f, face, size, x + o, y + o, t, SHADOW);
            c.text(f, face, size, x, y, t, col);
        };
        // Heading.
        let kick = ch * 0.035;
        let mut y = ch * 0.13;
        let k = "OCTAVIANUS  -  MISSION SKIPPED";
        c.text_centred(f, Face::Belleza, kick, cw / 2.0, y, k, NOTE);
        y += ch * 0.085;
        let title_size = ch * 0.07;
        let tw = Canvas::measure(f, Face::Cinzel, title_size, m.title);
        shadowed(&mut c, Face::Cinzel, title_size, (cw - tw) / 2.0, y, m.title, HEAD);
        y += ch * 0.04;
        c.line((cw * 0.3, y), (cw * 0.7, y), (ch * 0.003).max(1.0), RULE);
        y += ch * 0.07;
        // What happened, as a list; wrapped to the card's width, the text
        // shrinking until it fits above the prompt.
        let bottom = ch * 0.86;
        let width = cw - pad * 2.0;
        let mut size = ch * 0.04;
        let lines = loop {
            let lines: Vec<Vec<String>> = m.recap.iter().map(|p| wrap(f, size, p, width - size * 1.2)).collect();
            let n: usize = lines.iter().map(Vec::len).sum();
            let need = n as f32 * size * 1.3 + lines.len() as f32 * size * 0.45;
            if y + need <= bottom || size < ch * 0.022 {
                break lines;
            }
            size *= 0.94;
        };
        for para in &lines {
            c.diamond(pad + size * 0.3, y - size * 0.33, size * 0.16, NOTE);
            for l in para {
                shadowed(&mut c, Face::Belleza, size, pad + size * 1.0, y, l, BODY);
                y += size * 1.3;
            }
            y += size * 0.45;
        }
        c.text_centred(f, Face::Belleza, ch * 0.032, cw / 2.0, ch * 0.93, prompt, NOTE);
        let x0 = ((ww - cw) / 2.0).max(0.0) as u32;
        let y0 = ((wh - ch) / 2.0).max(0.0) as u32;
        Some((c, x0, y0))
    }
}

/// Greedy word wrap of `text` at `size` pixels to `width`.
fn wrap(f: &Fonts, size: f32, text: &str, width: f32) -> Vec<String> {
    let mut out = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        let next = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
        if !line.is_empty() && Canvas::measure(f, Face::Belleza, size, &next) > width {
            out.push(std::mem::take(&mut line));
            line = word.to_string();
        } else {
            line = next;
        }
    }
    if !line.is_empty() {
        out.push(line);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_recap_fits_a_small_window() {
        let mut r = Recap::new();
        for m in sor_machine::octavian::MISSIONS {
            assert!(!m.recap.is_empty(), "{} has no recap", m.id);
            r.show(m);
            let (c, x, y) = r.paint(1280, 720, "Press Enter to continue").expect("painted");
            assert!((c.w as f32 / c.h as f32 - 16.0 / 9.0).abs() < 0.02, "card is 16:9");
            assert!(x + c.w <= 1280 && y + c.h <= 720);
        }
    }

    /// `SOR_MENU_SHOTS=dir [SOR_SHOT_SIZE=WxH] cargo test -p reforged recap_shot -- --ignored`
    #[test]
    #[ignore]
    fn recap_shot() {
        let Some(dir) = std::env::var_os("SOR_MENU_SHOTS") else { return };
        let (w, h) = crate::ui::shot_size();
        let mut r = Recap::new();
        r.show(&sor_machine::octavian::MISSIONS[1]);
        let (c, x0, y0) = r.paint(w, h, "Press Enter to continue").expect("painted");
        let mut img = vec![30u8; (w * h * 4) as usize];
        let px = c.straight();
        for y in 0..c.h {
            for x in 0..c.w {
                let s = ((y * c.w + x) * 4) as usize;
                let a = px[s + 3] as f32 / 255.0;
                let o = (((y + y0) * w + x + x0) * 4) as usize;
                for i in 0..3 {
                    img[o + i] = (px[s + i] as f32 * a + img[o + i] as f32 * (1.0 - a)) as u8;
                }
                img[o + 3] = 255;
            }
        }
        for p in img.chunks_mut(4) {
            p[3] = 255;
        }
        crate::bugreport::write_png(&std::path::Path::new(&dir).join(format!("recap-{w}x{h}.png")), w, h, &img).unwrap();
    }

    #[test]
    fn closes_only_after_a_moment() {
        let mut r = Recap::new();
        r.show(&sor_machine::octavian::MISSIONS[0]);
        assert!(!r.confirm());
        r.shown = r.shown.map(|(m, _)| (m, Instant::now() - ARM));
        assert!(r.confirm());
        assert!(!r.active());
    }
}

