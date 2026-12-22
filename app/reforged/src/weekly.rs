//! Weekly Challenge (title > More Modes): the week's page, the line over
//! the fight, the end card, and the best scores (`weekly-challenge.ini`,
//! one line a week). The fight itself is `sor_machine::weekly`, played by
//! the Arena Maker's game side.
//!
//! Everything is on this PC: the week comes from the PC's own date, and no
//! score leaves it.

use std::path::{Path, PathBuf};

use sor_machine::arena_file::{Side, Sky, Win};
use sor_machine::arena_maker::{self as maker, MakerHandle};
use sor_machine::weekly::{self, Challenge, Handle, Medal, Phase, Score, Twist, Week};

use crate::coop_menu::{shadowed, DIM, GOLD, LIT, NOTE, OFF};
use crate::input::btn;
use crate::ui::{rgb, Canvas, Face, Fonts, Rgba};

/// Weeks of results the page lists under this one's.
const PAST: usize = 5;
/// Ticks the end card waits before it listens (attacks are being mashed).
const CARD_WAIT: u32 = 60;

/// One week's line in the records file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Entry {
    /// `weekly::GEN` it was fought under.
    pub gen: u32,
    pub best: u32,
    pub medal: Medal,
    pub tries: u32,
}

/// The records file: lines `2026-12-21 = 3450 gold 4 1` (Monday = best
/// score, best medal, tries, rules).
pub fn parse(text: &str) -> Vec<(String, Entry)> {
    text.lines()
        .filter_map(|l| {
            let (k, v) = l.split_once('=')?;
            let mut w = v.split_whitespace();
            let best = w.next()?.parse().ok()?;
            let medal = w.next()?;
            let medal = Medal::ALL.into_iter().find(|m| m.name() == medal)?;
            let e = Entry { best, medal, tries: w.next()?.parse().ok()?, gen: w.next()?.parse().ok()? };
            Some((k.trim().to_string(), e))
        })
        .collect()
}

pub fn print(v: &[(String, Entry)]) -> String {
    let mut o = String::from("# Weekly Challenge (title > More Modes): Monday of the week = best score, best medal, tries, rules\n");
    for (k, e) in v {
        o += &format!("{k} = {} {} {} {}\n", e.best, e.medal.name(), e.tries, e.gen);
    }
    o
}

/// What the page shows.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Page {
    pub name: String,
    pub week: String,
    pub left: String,
    pub lines: Vec<(&'static str, String)>,
    pub medals: [String; 3],
    pub best: Option<Entry>,
    /// Earlier weeks, newest first.
    pub past: Vec<(String, Entry)>,
    pub cursor: usize,
}

/// Over the fight.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Banner {
    pub head: String,
    pub sub: String,
    pub twist: &'static str,
}

/// The end card.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Card {
    pub name: String,
    pub score: Score,
    /// Best before this try.
    pub before: Option<Entry>,
    /// Cheats were on: nothing is kept.
    pub cheated: bool,
    pub cursor: usize,
}

/// What the page or the card was asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pick {
    Fight,
    Back,
}

pub struct Weekly {
    pub game: Option<Handle>,
    maker: Option<MakerHandle>,
    records: Option<PathBuf>,
    book: Vec<(String, Entry)>,
    /// The week's page is up.
    pub open: bool,
    challenge: Option<Challenge>,
    cursor: usize,
    prev: u16,
    /// Ticks the end card has been up.
    card_for: u32,
    /// The try on the card has been written down.
    kept: bool,
    before: Option<Entry>,
    cheated: bool,
}

fn now() -> u64 {
    // Tests: SOR_WEEKLY_NOW=SECONDS.
    std::env::var("SOR_WEEKLY_NOW")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or_else(|| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()))
}

impl Weekly {
    pub fn new() -> Weekly {
        Weekly { game: None, maker: None, records: None, book: Vec::new(), open: false, challenge: None, cursor: 0, prev: 0xffff, card_for: 0, kept: false, before: None, cheated: false }
    }

    pub fn set_records(&mut self, path: PathBuf) {
        self.book = parse(&std::fs::read_to_string(&path).unwrap_or_default());
        self.records = Some(path);
    }

    /// The game side, once the Arena Maker's is in.
    pub fn install(&mut self, m: &mut sor_machine::Machine, maker: &MakerHandle) {
        self.game = Some(weekly::install(m, maker.clone()));
        self.maker = Some(maker.clone());
    }

    fn entry(&self, w: Week) -> Option<Entry> {
        let k = w.key();
        self.book.iter().find(|(x, e)| *x == k && e.gen == weekly::GEN).map(|e| e.1)
    }

    fn phase(&self) -> Phase {
        self.game.as_ref().map_or(Phase::Off, |h| weekly::lock(h).phase)
    }

    /// A run is on (from Fight on the page until the title is back).
    pub fn on(&self) -> bool {
        self.phase() != Phase::Off
    }

    /// On the way from the title to the place, which is not up yet.
    pub fn way(&self) -> bool {
        self.phase() == Phase::Going && self.game.as_ref().is_some_and(|h| weekly::lock(h).tries == 0)
    }

    /// The try has not begun: the difficulty can still be set.
    pub fn lines_up(&self) -> bool {
        self.phase() == Phase::Going
    }

    /// The title could not be kept: the game's own way back to it.
    pub fn leave(&mut self) {
        if let Some(g) = &self.game {
            weekly::lock(g).leave = true;
        }
    }

    pub fn name(&self) -> String {
        self.challenge.as_ref().map(|c| c.arena.name.clone()).unwrap_or_default()
    }

    pub fn sky(&self) -> Sky {
        self.challenge.as_ref().map_or(Sky::Clear, |c| c.arena.sky)
    }

    /// The arena mix's modifiers for the week's rule.
    pub fn mods(&self) -> u32 {
        self.challenge.as_ref().map_or(0, |c| c.twist.mods())
    }

    /// Opens the week's page.
    pub fn show(&mut self) {
        let c = weekly::challenge(Week::of(now()));
        println!("reforged: weekly challenge {}: {}", c.week.key(), c.arena.name);
        self.challenge = Some(c);
        self.open = true;
        self.cursor = 0;
        self.prev = 0xffff;
    }

    fn choose(cursor: &mut usize, new: u16, over: Option<usize>, moved: bool, clicked: bool) -> Option<Pick> {
        if new & (btn::UP | btn::DOWN) != 0 {
            *cursor ^= 1;
        }
        let mut go = new & (btn::CROSS | btn::START) != 0;
        if let Some(i) = over {
            if moved || clicked {
                *cursor = i;
            }
            go |= clicked;
        }
        if new & (btn::CIRCLE | btn::TRIANGLE) != 0 {
            Some(Pick::Back)
        } else if go {
            Some([Pick::Fight, Pick::Back][*cursor])
        } else {
            None
        }
    }

    /// The page, once a frame while it is up.
    pub fn page_frame(&mut self, buttons: u16, pointer: Option<(f32, f32)>, moved: bool, clicked: bool) -> Option<Pick> {
        let new = buttons & !self.prev;
        self.prev = buttons;
        // Monday came while the page was up.
        if self.challenge.as_ref().is_some_and(|c| c.week != Week::of(now())) {
            self.show();
            return None;
        }
        let r = Self::choose(&mut self.cursor, new, pointer.and_then(hit), moved, clicked);
        if r == Some(Pick::Back) {
            self.open = false;
        }
        r
    }

    /// Starts the week's fight: the area it is in.
    pub fn start(&mut self) -> Option<(u16, u8)> {
        let (c, g, m) = (self.challenge.clone()?, self.game.as_ref()?, self.maker.as_ref()?);
        {
            let mut s = maker::lock(m);
            s.set(c.arena.clone(), None);
            // Tests: SOR_WEEKLY_SLAY=N, one foe falls every N ticks.
            s.test_slay = std::env::var("SOR_WEEKLY_SLAY").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
        }
        let at = (c.arena.place, c.arena.scene);
        weekly::lock(g).start(c, false);
        self.open = false;
        self.kept = false;
        self.cheated = false;
        self.card_for = 0;
        self.prev = 0xffff;
        Some(at)
    }

    pub fn stop(&mut self) {
        if !self.on() {
            return;
        }
        if let (Some(g), Some(m)) = (&self.game, &self.maker) {
            weekly::lock(g).stop();
            maker::lock(m).stop();
        }
    }

    /// Once a frame during a run. `cheats`: any cheat is on now. Returns
    /// (the card has the input, the title is wanted).
    pub fn frame(&mut self, buttons: u16, cheats: bool, pointer: Option<(f32, f32)>, moved: bool, clicked: bool) -> (bool, bool) {
        let Some(g) = self.game.clone() else { return (false, false) };
        let (phase, score, gone) = {
            let mut s = weekly::lock(&g);
            for l in s.log.drain(..) {
                println!("reforged: {l}");
            }
            (s.phase, s.score, s.gone)
        };
        let new = buttons & !self.prev;
        self.prev = buttons;
        if gone {
            return (false, false);
        }
        if !matches!(phase, Phase::Won | Phase::Fell) {
            self.card_for = 0;
            self.kept = false;
            self.cheated = cheats || self.cheated && phase == Phase::Fight;
            return (false, false);
        }
        if !std::mem::replace(&mut self.kept, true) {
            self.cursor = 0;
            self.keep(score);
        }
        self.card_for += 1;
        if self.card_for <= CARD_WAIT {
            return (true, false);
        }
        match Self::choose(&mut self.cursor, new, pointer.and_then(card_hit), moved, clicked) {
            Some(Pick::Fight) => {
                weekly::lock(&g).again();
                (true, false)
            }
            Some(Pick::Back) => (true, true),
            None => (true, false),
        }
    }

    /// Writes a finished try down (not one with cheats).
    fn keep(&mut self, s: Score) {
        let Some(w) = self.challenge.as_ref().map(|c| c.week) else { return };
        self.before = self.entry(w);
        if self.cheated {
            println!("reforged: weekly challenge: cheats were on, the score is not kept");
            return;
        }
        let old = self.before.unwrap_or(Entry { gen: weekly::GEN, ..Entry::default() });
        let e = Entry { best: old.best.max(s.total()), medal: old.medal.max(s.medal), tries: old.tries + 1, ..old };
        let k = w.key();
        self.book.retain(|x| x.0 != k);
        self.book.push((k, e));
        self.book.sort_by(|a, b| a.0.cmp(&b.0));
        if let Some(p) = &self.records {
            if let Err(e) = std::fs::write(p, print(&self.book)) {
                eprintln!("reforged: {}: {e}", p.display());
            }
        }
    }

    /// The wave being fought (the play test).
    pub fn wave(&self) -> Option<u32> {
        let on = self.phase() == Phase::Fight;
        on.then(|| self.maker.as_ref().map(|m| maker::lock(m).wave)).flatten()
    }

    pub fn page(&self) -> Option<Page> {
        let c = self.challenge.as_ref().filter(|_| self.open)?;
        let k = c.week.key();
        let past = self.book.iter().rev().filter(|x| x.0 < k).take(PAST).cloned().collect();
        Some(Page { name: c.arena.name.clone(), week: format!("Week of {}", c.week.text()), left: left_text(c.week.left(now())), lines: about(c), medals: medals(c), best: self.entry(c.week), past, cursor: self.cursor })
    }

    pub fn banner(&self) -> Option<Banner> {
        let c = self.challenge.as_ref()?;
        let phase = self.phase();
        if !matches!(phase, Phase::Going | Phase::Fight) || self.way() || weekly::lock(self.game.as_ref()?).gone {
            return None;
        }
        let m = maker::lock(self.maker.as_ref()?);
        // (Loading, or the last try's fight is still there.)
        if phase == Phase::Going && (m.tables.is_none() || m.phase == maker::Phase::Won || m.phase == maker::Phase::Fight && m.clock > 0) {
            return None;
        }
        if phase == Phase::Going {
            return Some(Banner { head: c.arena.name.clone(), sub: "Cross / A or Space begins".into(), twist: c.twist.text() });
        }
        let secs = m.clock / maker::TICKS;
        let n = c.arena.waves.len() as u32;
        let head = match m.time_left() {
            Some(t) => format!("Stay alive   {}", clock(t)),
            None => format!("Wave {} of {n}   {}", m.wave.clamp(1, n), clock(secs)),
        };
        let mut sub = format!("{} beaten   {} standing", m.beaten, m.foes);
        if m.champions > 0 && c.arena.win == Win::Champion {
            sub += "   The champion still lives";
        }
        Some(Banner { head, sub, twist: c.twist.text() })
    }

    pub fn card(&self) -> Option<Card> {
        if !matches!(self.phase(), Phase::Won | Phase::Fell) || !self.kept || weekly::lock(self.game.as_ref()?).gone {
            return None;
        }
        let score = weekly::lock(self.game.as_ref()?).score;
        Some(Card { name: self.name(), score, before: self.before, cheated: self.cheated, cursor: self.cursor })
    }
}

fn clock(s: u32) -> String {
    format!("{}:{:02}", s / 60, s % 60)
}

fn plural(n: u64, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

fn left_text(secs: u64) -> String {
    let (d, h) = (secs / 86_400, secs / 3600 % 24);
    match (d, h) {
        (0, 0) => "A new one in less than an hour".into(),
        (0, h) => format!("A new one in {}", plural(h, "hour", "hours")),
        (d, 0) => format!("A new one in {}", plural(d, "day", "days")),
        (d, h) => format!("A new one in {} and {}", plural(d, "day", "days"), plural(h, "hour", "hours")),
    }
}

/// What the week holds, in lines.
fn about(c: &Challenge) -> Vec<(&'static str, String)> {
    use sor_machine::arena_catalog::{body_name, weapon_name};
    let a = &c.arena;
    let mut v = vec![("Where", maker::place(a).map_or("", |p| p.name).to_string())];
    let waves = plural(a.waves.len() as u64, "wave", "waves");
    v.push((
        "To win",
        match a.win {
            Win::All => format!("Beat all {waves}"),
            Win::Survive(s) => format!("Stay alive for {}", clock(s as u32)),
            Win::Champion => "Beat the champion, who comes last".into(),
        },
    ));
    let foes: Vec<u8> = a.waves.iter().flat_map(|w| &w.fighters).filter(|f| f.side != Side::Ally).map(|f| f.body).collect();
    let mut kinds: Vec<u8> = foes.clone();
    kinds.sort_unstable();
    kinds.dedup();
    let foes_text = kinds.iter().filter_map(|&k| body_name(k).map(|n| (n, foes.iter().filter(|&&b| b == k).count() as u64))).map(|(n, k)| plural(k, &n.to_lowercase(), &many(&n.to_lowercase()))).collect::<Vec<_>>().join(", ");
    v.push(("Enemies", if matches!(a.win, Win::Survive(_)) { format!("{foes_text}, over and over") } else { foes_text }));
    let allies = a.fighters() - foes.len();
    if allies > 0 {
        v.push(("With you", plural(allies as u64, "ally", "allies")));
    }
    let gear: Vec<&str> = c.gear.iter().flatten().filter_map(|&i| weapon_name(i)).collect();
    v.push(("You carry", if gear.is_empty() { "Nothing: arm yourself in there".into() } else { gear.join(" and ") }));
    if a.sky != Sky::Clear {
        v.push(("Weather", a.sky.name().into()));
    }
    if c.twist != Twist::None {
        v.push(("Special rule", c.twist.text().into()));
    }
    v
}

fn many(n: &str) -> String {
    format!("{n}s")
}

/// What bronze, silver and gold ask for.
fn medals(c: &Challenge) -> [String; 3] {
    let silver = if c.par == 0 { format!("Win with {} beaten", c.target) } else { format!("Win within {}", clock(c.par)) };
    ["Win".into(), silver.clone(), format!("{silver}, half your life left")]
}

// Layout, shares of the window height.
const BUTTONS_Y: f32 = 0.855;
const BUTTON_STEP: f32 = 0.055;
const CARD_Y: f32 = 0.78;

fn row(p: (f32, f32), y: f32) -> Option<usize> {
    if !(0.3..=0.7).contains(&p.0) {
        return None;
    }
    let i = ((p.1 - y) / BUTTON_STEP).round();
    ((0.0..2.0).contains(&i) && (p.1 - y - i * BUTTON_STEP).abs() < BUTTON_STEP * 0.45).then_some(i as usize)
}

fn hit(p: (f32, f32)) -> Option<usize> {
    row(p, BUTTONS_Y)
}

fn card_hit(p: (f32, f32)) -> Option<usize> {
    row(p, CARD_Y)
}

fn medal_colour(m: Medal) -> Rgba {
    match m {
        Medal::None => OFF,
        Medal::Bronze => rgb(0xc08457, 1.0),
        Medal::Silver => rgb(0xd3d8de, 1.0),
        Medal::Gold => rgb(0xf0c659, 1.0),
    }
}

fn medal(c: &mut Canvas, x: f32, y: f32, r: f32, m: Medal) {
    let col = medal_colour(m);
    if m == Medal::None {
        c.ellipse_line(x, y, r, r, (r * 0.14).max(1.0), col);
        return;
    }
    c.ellipse(x, y, r, r, [col[0] * 0.55, col[1] * 0.55, col[2] * 0.55, 1.0]);
    c.ellipse(x, y, r * 0.84, r * 0.84, col);
    c.diamond(x, y, r * 0.42, [col[0] * 0.5, col[1] * 0.5, col[2] * 0.5, 0.9]);
}

fn number(n: u32) -> String {
    let s = n.to_string();
    let mut o = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            o.push(',');
        }
        o.push(ch);
    }
    o
}

fn buttons(c: &mut Canvas, f: &Fonts, hf: f32, cx: f32, y0: f32, names: [&str; 2], cursor: usize) {
    for (i, n) in names.iter().enumerate() {
        let lit = i == cursor;
        let size = hf * if lit { 0.043 } else { 0.037 };
        let y = hf * (y0 + BUTTON_STEP * i as f32) + size * 0.33;
        if lit {
            let tw = Canvas::measure(f, Face::Cinzel, size, n);
            let ry = y - size * 0.33;
            for s in [-1.0f32, 1.0] {
                let a = cx + s * (tw / 2.0 + hf * 0.02);
                let b = a + s * hf * 0.06;
                c.line((a.min(b), ry), (a.max(b), ry), (hf * 0.0025).max(1.0), [GOLD[0], GOLD[1], GOLD[2], 0.8]);
            }
        }
        shadowed(c, f, Face::Cinzel, size, cx, y, n, if lit { LIT } else { DIM });
    }
}

fn rule(c: &mut Canvas, hf: f32, cx: f32, y: f32, half: f32) {
    c.line((cx - hf * half, y), (cx + hf * half, y), (hf * 0.002).max(1.0), [GOLD[0], GOLD[1], GOLD[2], 0.6]);
}

/// The week's page, over the whole window.
pub fn paint_page(f: &Fonts, w: u32, h: u32, v: &Page) -> Canvas {
    let mut c = Canvas::new(w, h);
    let (wf, hf) = (w as f32, h as f32);
    c.rect_with(0.0, 0.0, wf, hf, |x, _| {
        let t = ((x - 0.5) / 0.5).abs().min(1.0);
        [0.035, 0.025, 0.015, 0.99 - 0.12 * t * t]
    });
    let cx = wf / 2.0;
    shadowed(&mut c, f, Face::Belleza, hf * 0.03, cx, hf * 0.085, &format!("Weekly Challenge   {}", v.week), NOTE);
    shadowed(&mut c, f, Face::Cinzel, hf * 0.068, cx, hf * 0.165, &v.name, GOLD);
    rule(&mut c, hf, cx, hf * 0.19, 0.3);
    shadowed(&mut c, f, Face::Belleza, hf * 0.026, cx, hf * 0.225, &v.left, DIM);
    // Left: the fight. The page is as wide as a 4:3 window allows.
    let x = cx - hf * 0.62;
    let size = hf * 0.027;
    for (i, (k, t)) in v.lines.iter().enumerate() {
        let y = hf * (0.3 + 0.045 * i as f32);
        c.text(f, Face::Belleza, size, x, y, k, [GOLD[0], GOLD[1], GOLD[2], 0.8]);
        c.text(f, Face::Belleza, size, x + hf * 0.15, y, t, LIT);
    }
    // Below: the medals and the scores.
    let top = 0.64;
    c.text(f, Face::Cinzel, hf * 0.028, x, hf * top, "Medals", GOLD);
    for (i, t) in v.medals.iter().enumerate() {
        let y = hf * (top + 0.045 * (i + 1) as f32);
        let m = Medal::ALL[i + 1];
        let got = v.best.is_some_and(|b| b.medal >= m);
        medal(&mut c, x + hf * 0.014, y - size * 0.3, hf * 0.013, if got { m } else { Medal::None });
        c.text(f, Face::Belleza, size, x + hf * 0.045, y, t, if got { medal_colour(m) } else { DIM });
    }
    let mx = cx + hf * 0.02;
    c.text(f, Face::Cinzel, hf * 0.028, mx, hf * top, "Your best", GOLD);
    match &v.best {
        Some(b) => {
            c.text(f, Face::Cinzel, hf * 0.045, mx, hf * (top + 0.06), &number(b.best), LIT);
            c.text(f, Face::Belleza, size, mx, hf * (top + 0.105), &plural(b.tries as u64, "try", "tries"), DIM);
        }
        None => {
            c.text(f, Face::Belleza, size, mx, hf * (top + 0.05), "Not fought yet", DIM);
        }
    }
    let px = cx + hf * 0.27;
    if !v.past.is_empty() {
        c.text(f, Face::Cinzel, hf * 0.028, px, hf * top, "Weeks before", GOLD);
        for (i, (k, e)) in v.past.iter().enumerate() {
            let y = hf * (top + 0.038 * (i + 1) as f32);
            medal(&mut c, px + hf * 0.012, y - size * 0.3, hf * 0.01, e.medal);
            c.text(f, Face::Belleza, size * 0.92, px + hf * 0.035, y, k, DIM);
            c.text_right(f, Face::Belleza, size * 0.92, cx + hf * 0.62, y, &number(e.best), LIT);
        }
    }
    buttons(&mut c, f, hf, cx, BUTTONS_Y, ["Fight", "Back"], v.cursor);
    c
}

/// The fight's line, top middle: (canvas, x, y).
pub fn paint_banner(f: &Fonts, w: u32, h: u32, b: &Banner) -> (Canvas, u32, u32) {
    let hf = h as f32;
    let cw = (hf * 0.9).min(w as f32).max(1.0);
    let line = hf * 0.07;
    let mut c = Canvas::new(cw.ceil() as u32, (line * 1.9).ceil().max(1.0) as u32);
    let cx = cw / 2.0;
    shadowed(&mut c, f, Face::Cinzel, line * 0.5, cx, line * 0.65, &b.head, GOLD);
    shadowed(&mut c, f, Face::Belleza, line * 0.36, cx, line * 1.15, &b.sub, NOTE);
    if !b.twist.is_empty() {
        shadowed(&mut c, f, Face::Belleza, line * 0.3, cx, line * 1.6, b.twist, DIM);
    }
    (c, ((w as f32 - cw) / 2.0).max(0.0) as u32, (hf * 0.03) as u32)
}

/// The dark page between the title and the fight.
pub fn paint_way(f: &Fonts, w: u32, h: u32, name: &str) -> Canvas {
    let mut c = Canvas::new(w, h);
    let hf = h as f32;
    c.fill_with(|_, _| [0.0, 0.0, 0.0, 1.0]);
    shadowed(&mut c, f, Face::Cinzel, hf * 0.039, w as f32 / 2.0, hf * 0.072, name, GOLD);
    shadowed(&mut c, f, Face::Belleza, hf * 0.025, w as f32 / 2.0, hf * 0.118, "Weekly Challenge", NOTE);
    c
}

/// The end card, over the whole window.
pub fn paint_card(f: &Fonts, w: u32, h: u32, v: &Card) -> Canvas {
    let mut c = Canvas::new(w, h);
    let (wf, hf) = (w as f32, h as f32);
    c.rect_with(0.0, 0.0, wf, hf, |x, _| {
        let t = ((x - 0.5) / 0.5).abs().min(1.0);
        [0.035, 0.025, 0.015, 0.88 - 0.35 * t * t]
    });
    let cx = wf / 2.0;
    let s = &v.score;
    shadowed(&mut c, f, Face::Belleza, hf * 0.03, cx, hf * 0.13, &v.name, NOTE);
    shadowed(&mut c, f, Face::Cinzel, hf * 0.07, cx, hf * 0.215, if s.won { "Victory" } else { "You fell" }, GOLD);
    if s.won {
        medal(&mut c, cx, hf * 0.3, hf * 0.045, s.medal);
    }
    let total = s.total();
    shadowed(&mut c, f, Face::Cinzel, hf * 0.08, cx, hf * 0.42, &number(total), LIT);
    let line = match (v.cheated, v.before) {
        (true, _) => "Cheats were on: this score is not kept".to_string(),
        (_, None) => "Your first score this week".into(),
        (_, Some(b)) if total > b.best => format!("A new best, the old one was {}", number(b.best)),
        (_, Some(b)) => format!("Your best is {}", number(b.best)),
    };
    shadowed(&mut c, f, Face::Belleza, hf * 0.03, cx, hf * 0.468, &line, NOTE);
    rule(&mut c, hf, cx, hf * 0.495, 0.3);
    let mut rows = vec![(format!("{} beaten", plural(s.beaten as u64, "enemy", "enemies")), s.beaten * weekly::PER_FOE)];
    if s.won {
        rows.push(("Victory".into(), weekly::FOR_WIN));
        if s.under > 0 {
            rows.push((format!("Time {}, {} under", clock(s.secs), clock(s.under)), s.under * weekly::PER_SECOND));
        }
        rows.push((format!("{}% life left", s.life), s.life * weekly::PER_LIFE));
    }
    let size = hf * 0.03;
    for (i, (t, n)) in rows.iter().enumerate() {
        let y = hf * (0.545 + 0.045 * i as f32);
        c.text(f, Face::Belleza, size, cx - hf * 0.28, y, t, DIM);
        c.text_right(f, Face::Cinzel, size, cx + hf * 0.28, y, &number(*n), LIT);
    }
    buttons(&mut c, f, hf, cx, CARD_Y, ["Fight again", "Leave the arena"], v.cursor);
    c
}

/// The records file's path in the settings folder.
pub fn records_in(dir: &Path) -> PathBuf {
    dir.join("weekly-challenge.ini")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_read_back_and_bad_lines_are_left_out() {
        let v = vec![
            ("2026-12-14".to_string(), Entry { gen: 1, best: 900, medal: Medal::None, tries: 2 }),
            ("2026-12-21".to_string(), Entry { gen: 1, best: 3450, medal: Medal::Gold, tries: 4 }),
        ];
        assert_eq!(parse(&print(&v)), v);
        assert_eq!(parse("hello\n2026-12-21 = x gold 1 1\n2026-12-21 = 5 tin 1 1\n= \n2026-12-21 = 5"), vec![]);
    }

    fn rig() -> (Weekly, PathBuf) {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let p = std::env::temp_dir().join(format!("sor-weekly-{}-{n}.ini", std::process::id()));
        let _ = std::fs::remove_file(&p);
        let mut w = Weekly::new();
        w.set_records(p.clone());
        (w.game, w.maker) = (Some(Handle::default()), Some(MakerHandle::default()));
        (w, p)
    }

    /// Ends the try: as the game side does when it is over.
    fn end(w: &mut Weekly, won: bool, beaten: u32, secs: u32, life: u32) {
        let c = w.challenge.clone().unwrap();
        w.frame(0, false, None, false, false);
        let mut s = weekly::lock(w.game.as_ref().unwrap());
        s.score = Score::new(&c, won, beaten, secs, life);
        s.phase = if won { Phase::Won } else { Phase::Fell };
    }

    #[test]
    fn a_controller_reaches_every_button() {
        let (mut w, p) = rig();
        w.show();
        let press = |w: &mut Weekly, b: u16| {
            w.page_frame(0, None, false, false);
            w.page_frame(b, None, false, false)
        };
        // Cross still held from the list does not start the fight.
        assert_eq!(w.page_frame(btn::CROSS, None, false, false), None);
        assert_eq!(press(&mut w, btn::DOWN), None);
        assert_eq!(press(&mut w, btn::CROSS), Some(Pick::Back));
        w.show();
        assert_eq!(press(&mut w, btn::TRIANGLE), Some(Pick::Back));
        assert!(!w.open);
        w.show();
        assert_eq!(press(&mut w, btn::CROSS), Some(Pick::Fight));
        assert!(w.start().is_some() && w.on() && w.way());
        // The mouse finds the same two.
        assert_eq!(hit((0.5, BUTTONS_Y)), Some(0));
        assert_eq!(hit((0.5, BUTTONS_Y + BUTTON_STEP)), Some(1));
        assert_eq!(hit((0.5, 0.5)), None);
        let _ = std::fs::remove_file(p);
    }

    #[test]
    fn the_best_score_is_kept_and_cheats_are_not() {
        let (mut w, p) = rig();
        w.show();
        w.start().unwrap();
        weekly::lock(w.game.as_ref().unwrap()).phase = Phase::Fight;
        end(&mut w, true, 9, 60, 80);
        assert_eq!(w.frame(0, false, None, false, false), (true, false));
        let best = w.card().unwrap().score.total();
        assert!(w.card().unwrap().before.is_none());
        // A button mashed as the card comes up does nothing yet.
        w.frame(btn::CROSS, false, None, false, false);
        assert_eq!(w.phase(), Phase::Won);
        for _ in 0..=CARD_WAIT {
            w.frame(0, false, None, false, false);
        }
        w.frame(btn::CROSS, false, None, false, false);
        assert_eq!(w.phase(), Phase::Going, "fight again");
        // A worse try leaves the best alone but counts.
        weekly::lock(w.game.as_ref().unwrap()).phase = Phase::Fight;
        end(&mut w, false, 2, 30, 0);
        w.frame(0, false, None, false, false);
        let e = parse(&std::fs::read_to_string(&p).unwrap());
        assert_eq!((e.len(), e[0].1.best, e[0].1.tries), (1, best, 2));
        // A cheat at any moment of the fight: not kept, and says so.
        weekly::lock(w.game.as_ref().unwrap()).again();
        w.frame(0, false, None, false, false);
        weekly::lock(w.game.as_ref().unwrap()).phase = Phase::Fight;
        w.frame(0, true, None, false, false);
        end(&mut w, true, 99, 1, 100);
        w.frame(0, false, None, false, false);
        assert!(w.card().unwrap().cheated);
        assert_eq!(parse(&std::fs::read_to_string(&p).unwrap())[0].1.best, best);
        // Back to the title.
        for _ in 0..=CARD_WAIT {
            w.frame(0, false, None, false, false);
        }
        assert_eq!(w.frame(btn::CIRCLE, false, None, false, false), (true, true));
        w.stop();
        assert!(!w.on() && maker::lock(w.maker.as_ref().unwrap()).arena.is_none());
        let _ = std::fs::remove_file(p);
    }

    #[test]
    fn time_left_reads_well() {
        assert_eq!(left_text(3 * 86_400 + 5 * 3600 + 9), "A new one in 3 days and 5 hours");
        assert_eq!(left_text(86_400), "A new one in 1 day");
        assert_eq!(left_text(3601), "A new one in 1 hour");
        assert_eq!(left_text(59), "A new one in less than an hour");
    }

    /// Every line of the page fits its column, on any week and window.
    #[test]
    fn the_page_fits() {
        let f = Fonts::new();
        for n in 2900..3200 {
            let c = weekly::challenge(Week(n));
            for (k, t) in about(&c) {
                let w = Canvas::measure(&f, Face::Belleza, 27.0, &t);
                assert!(w <= 1090.0, "week {n} {k}: {t} is {w} wide");
            }
            for t in medals(&c) {
                let w = Canvas::measure(&f, Face::Belleza, 27.0, &t);
                assert!(w <= 575.0, "week {n}: {t} is {w} wide");
            }
            assert!(about(&c).len() <= 7, "week {n}");
        }
    }

    /// `SOR_MENU_SHOTS=dir cargo test -p reforged weekly_shots -- --ignored`
    #[test]
    #[ignore]
    fn weekly_shots() {
        let Some(dir) = std::env::var_os("SOR_MENU_SHOTS") else { return };
        let f = Fonts::new();
        let (w, h) = crate::ui::shot_size();
        let save = |c: &Canvas, name: &str| {
            let file = std::fs::File::create(Path::new(&dir).join(name)).unwrap();
            let mut e = png::Encoder::new(std::io::BufWriter::new(file), c.w, c.h);
            e.set_color(png::ColorType::Rgba);
            e.set_depth(png::BitDepth::Eight);
            e.write_header().unwrap().write_image_data(&c.bytes()).unwrap();
        };
        let (mut wk, p) = rig();
        let now = Week::of(now());
        wk.book = (1..=5).map(|k| (Week(now.0 - k).key(), Entry { gen: weekly::GEN, best: 700 + 811 * k, medal: Medal::ALL[k as usize % 4], tries: k })).collect();
        wk.book.push((now.key(), Entry { gen: weekly::GEN, best: 3120, medal: Medal::Silver, tries: 3 }));
        wk.book.sort_by(|a, b| a.0.cmp(&b.0));
        wk.show();
        save(&paint_page(&f, w, h, &wk.page().unwrap()), "weekly-page.png");
        let c = wk.challenge.clone().unwrap();
        for (won, name) in [(true, "weekly-won.png"), (false, "weekly-fell.png")] {
            let score = Score::new(&c, won, if won { c.arena.fighters() as u32 } else { 4 }, c.par.max(40) - 31, 64);
            save(&paint_card(&f, w, h, &Card { name: wk.name(), score, before: wk.entry(now), cheated: false, cursor: 0 }), name);
        }
        let b = Banner { head: "Wave 2 of 4   1:07".into(), sub: "3 beaten   2 standing".into(), twist: Twist::Burning.text() };
        save(&paint_banner(&f, w, h, &b).0, "weekly-banner.png");
        let _ = std::fs::remove_file(p);
    }
}
