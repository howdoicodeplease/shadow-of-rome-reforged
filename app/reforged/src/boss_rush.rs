//! Boss Rush (title > More Modes): the clock and boss line over the game,
//! the end card, and the best times (`boss-rush.ini`, one set per
//! difficulty). The game side is `sor_machine::boss_rush`.

use std::path::{Path, PathBuf};

use sor_machine::boss_rush::{clock_text, Handle, Phase, Rush, BOSSES};
use sor_machine::difficulty::Level;

use crate::coop_menu::{shadowed, DIM, GOLD, LIT, NOTE};
use crate::input::btn;
use crate::ui::{Canvas, Face, Fonts};

/// Best times on one difficulty, in frames (0 = none yet).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Best {
    pub total: u32,
    pub splits: [u32; BOSSES.len()],
}

/// The records file's key for a level ("Shadow of Rome" -> "shadow_of_rome").
fn key(level: Level) -> String {
    level.name().to_ascii_lowercase().replace(|c: char| !c.is_ascii_alphanumeric(), "_")
}

/// One difficulty's best times from the records file's text.
pub fn parse(text: &str, level: Level) -> Best {
    let mut b = Best::default();
    let k = key(level);
    for l in text.lines() {
        let Some((name, v)) = l.split_once('=') else { continue };
        match name.trim().strip_prefix(k.as_str()) {
            Some("_total") => b.total = v.trim().parse().unwrap_or(0),
            Some("_bosses") => {
                for (s, v) in b.splits.iter_mut().zip(v.split_whitespace()) {
                    *s = v.parse().unwrap_or(0);
                }
            }
            _ => {}
        }
    }
    b
}

/// The records file's text with one difficulty's times replaced.
pub fn with_best(text: &str, level: Level, b: &Best) -> String {
    let k = key(level);
    let mine = [format!("{k}_total"), format!("{k}_bosses")];
    let mut out: String = text
        .lines()
        .filter(|l| !l.split_once('=').is_some_and(|(n, _)| mine.iter().any(|m| m == n.trim())))
        .map(|l| format!("{l}\n"))
        .collect();
    if out.is_empty() {
        out = "# Boss Rush (title > More Modes): best times per difficulty, in frames (60 a second)\n".into();
    }
    let splits = b.splits.map(|v| v.to_string()).join(" ");
    out + &format!("{k}_total = {}\n{k}_bosses = {splits}\n", b.total)
}

/// What the screen shows during a run.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Banner {
    pub name: &'static str,
    /// Boss number, from 1.
    pub no: usize,
    /// The clock in whole seconds (repainted once a second).
    pub secs: u32,
    pub falls: u32,
    /// Best total, in frames (0 = none yet).
    pub best: u32,
    /// The boss just fell: its time and the best before it.
    pub won: Option<(u32, u32)>,
}

/// The end card.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Card {
    pub total: u32,
    pub falls: u32,
    pub level: &'static str,
    /// Each boss's time, and whether it is a new best.
    pub splits: Vec<(u32, bool)>,
    /// Best total before this run (0 = none).
    pub before: u32,
}

/// The run on the PC's side: records and what to draw.
pub struct BossRush {
    pub game: Handle,
    records: Option<PathBuf>,
    /// The difficulty the run is on (known once the game is running).
    level: Option<Level>,
    /// Best times before the run.
    before: Best,
    /// Best times now.
    best: Best,
    /// Bosses whose times have been looked at.
    counted: usize,
    /// The whole run's time has been looked at.
    finished: bool,
    /// The run began at the first boss (else, a test: nothing is kept).
    whole: bool,
    prev: u16,
}

impl BossRush {
    pub fn new(game: Handle) -> BossRush {
        BossRush { game, records: None, level: None, before: Best::default(), best: Best::default(), counted: 0, finished: false, whole: true, prev: 0 }
    }

    pub fn set_records(&mut self, path: PathBuf) {
        self.records = Some(path);
    }

    fn state(&self) -> std::sync::MutexGuard<'_, Rush> {
        sor_machine::boss_rush::lock(&self.game)
    }

    pub fn on(&self) -> bool {
        self.state().phase != Phase::Off
    }

    /// A run begins with the new game about to start: where it starts.
    /// Tests: `SOR_BOSS_RUSH_AT=N` = at boss N (1 = the first),
    /// `SOR_RUSH_SLAY=F` = the bosses fall F frames into each fight.
    pub fn start(&mut self) -> sor_machine::debug::Place {
        let at = std::env::var("SOR_BOSS_RUSH_AT").ok().and_then(|v| v.parse::<usize>().ok()).unwrap_or(1);
        let at = at.clamp(1, BOSSES.len()) - 1;
        {
            let mut s = self.state();
            s.test_slay = std::env::var("SOR_RUSH_SLAY").ok().and_then(|v| v.parse().ok());
            s.start(at, false);
        }
        self.level = None;
        self.counted = 0;
        self.finished = false;
        self.whole = at == 0;
        self.before = Best::default();
        self.best = Best::default();
        let b = &BOSSES[at];
        sor_machine::debug::Place { area: b.area, door: b.door, scene: Some(b.scene as i16), area_type: Some(b.area_type), ..Default::default() }
    }

    pub fn stop(&mut self) {
        self.state().stop();
    }

    /// Once a frame during a run: records, and the end card's button.
    /// `level`: the game's difficulty. Returns true while the card takes
    /// the input.
    pub fn frame(&mut self, level: Option<Level>, buttons: u16) -> bool {
        let new = buttons & !self.prev;
        self.prev = buttons;
        let (phase, splits, clock) = {
            let s = self.state();
            (s.phase, s.splits.clone(), s.clock)
        };
        if self.level.is_none() && phase == Phase::Fight {
            self.level = level;
            if let (Some(l), Some(p)) = (level, &self.records) {
                self.before = parse(&std::fs::read_to_string(p).unwrap_or_default(), l);
                self.best = self.before;
            }
        }
        let mut better = false;
        for (k, &t) in splits.iter().enumerate().skip(self.counted) {
            let b = &mut self.best.splits[k];
            if *b == 0 || t < *b {
                *b = t;
                better = true;
            }
        }
        self.counted = self.counted.max(splits.len());
        if phase == Phase::Done && !self.finished {
            self.finished = true;
            if self.best.total == 0 || clock < self.best.total {
                self.best.total = clock;
                better = true;
            }
            println!("reforged: boss rush finished in {}", clock_text(clock));
        }
        if better && self.whole {
            self.write();
        }
        if phase != Phase::Done {
            return false;
        }
        if new & (btn::CROSS | btn::START) != 0 {
            self.state().leave = true;
        }
        true
    }

    fn write(&self) {
        let (Some(p), Some(l)) = (self.records.as_deref(), self.level) else { return };
        let old = std::fs::read_to_string(p).unwrap_or_default();
        if let Err(e) = std::fs::write(p, with_best(&old, l, &self.best)) {
            eprintln!("reforged: {}: {e}", p.display());
        }
    }

    /// The boss being fought, from 1 (None: no rush on).
    pub fn boss_no(&self) -> Option<u32> {
        let s = self.state();
        (s.phase != Phase::Off).then_some(s.at as u32 + 1)
    }

    pub fn banner(&self) -> Option<Banner> {
        let s = self.state();
        if !matches!(s.phase, Phase::Fight | Phase::Won) {
            return None;
        }
        let won = (s.phase == Phase::Won).then(|| (s.splits.last().copied().unwrap_or(0), self.before.splits[s.at]));
        Some(Banner { name: BOSSES[s.at].name, no: s.at + 1, secs: s.clock / 60, falls: s.falls, best: self.before.total, won })
    }

    pub fn card(&self) -> Option<Card> {
        let s = self.state();
        (s.phase == Phase::Done).then(|| Card {
            total: s.clock,
            falls: s.falls,
            level: self.level.map_or("", |l| l.name()),
            splits: s.splits.iter().zip(self.before.splits).map(|(&t, b)| (t, b == 0 || t < b)).collect(),
            before: self.before.total,
        })
    }
}

fn falls_text(n: u32) -> String {
    match n {
        0 => "No falls".into(),
        1 => "1 fall".into(),
        n => format!("{n} falls"),
    }
}

/// `m:ss` for the running clock.
fn seconds(s: u32) -> String {
    match s / 3600 {
        0 => format!("{}:{:02}", s / 60, s % 60),
        h => format!("{h}:{:02}:{:02}", s / 60 % 60, s % 60),
    }
}

/// The boss, the clock and the falls, top middle: (canvas, x, y).
pub fn paint_banner(f: &Fonts, w: u32, h: u32, b: &Banner) -> (Canvas, u32, u32) {
    let hf = h as f32;
    let cw = (hf * 0.9).min(w as f32).max(1.0);
    let line = hf * 0.07;
    let mut c = Canvas::new(cw.ceil() as u32, (line * 1.9).ceil().max(1.0) as u32);
    let cx = cw / 2.0;
    shadowed(&mut c, f, Face::Cinzel, line * 0.5, cx, line * 0.65, b.name, GOLD);
    let mid = match b.won {
        Some((t, best)) if best == 0 || t < best => format!("Beaten in {}, a new best", clock_text(t)),
        Some((t, best)) => format!("Beaten in {}, best {}", clock_text(t), clock_text(best)),
        None => seconds(b.secs),
    };
    shadowed(&mut c, f, Face::Cinzel, line * 0.42, cx, line * 1.2, &mid, LIT);
    let mut low = format!("Boss {} of {}   {}", b.no, BOSSES.len(), falls_text(b.falls));
    if b.best > 0 {
        low += &format!("   Best run {}", seconds(b.best / 60));
    }
    shadowed(&mut c, f, Face::Belleza, line * 0.32, cx, line * 1.68, &low, NOTE);
    (c, ((w as f32 - cw) / 2.0).max(0.0) as u32, (hf * 0.03) as u32)
}

/// The end card, over the whole window.
pub fn paint_card(f: &Fonts, w: u32, h: u32, v: &Card) -> Canvas {
    let mut c = Canvas::new(w, h);
    let (wf, hf) = (w as f32, h as f32);
    c.rect_with(0.0, 0.0, wf, hf, |x, _| {
        let t = ((x - 0.5) / 0.5).abs().min(1.0);
        [0.035, 0.025, 0.015, 0.9 - 0.3 * t * t]
    });
    let cx = wf / 2.0;
    shadowed(&mut c, f, Face::Cinzel, hf * 0.06, cx, hf * 0.13, "Every boss is beaten", GOLD);
    shadowed(&mut c, f, Face::Cinzel, hf * 0.075, cx, hf * 0.225, &clock_text(v.total), LIT);
    let record = match v.before {
        0 => "Your first full run".to_string(),
        b if v.total < b => format!("A new best, the old one was {}", clock_text(b)),
        b => format!("Best run {}", clock_text(b)),
    };
    let mut sub = format!("{record}   {}", falls_text(v.falls));
    if !v.level.is_empty() {
        sub = format!("{}   {sub}", v.level);
    }
    shadowed(&mut c, f, Face::Belleza, hf * 0.03, cx, hf * 0.275, &sub, NOTE);
    let rule = hf * 0.3;
    c.line((cx - hf * 0.42, rule), (cx + hf * 0.42, rule), (hf * 0.002).max(1.0), [GOLD[0], GOLD[1], GOLD[2], 0.6]);
    let size = hf * 0.028;
    for (k, (boss, &(t, new))) in BOSSES.iter().zip(&v.splits).enumerate() {
        let y = hf * (0.35 + 0.043 * k as f32);
        c.text(f, Face::Cinzel, size, cx - hf * 0.4, y, boss.name, LIT);
        c.text_right(f, Face::Cinzel, size, cx + hf * 0.25, y, &clock_text(t), if new { GOLD } else { DIM });
        if new && v.before > 0 {
            c.text(f, Face::Belleza, size, cx + hf * 0.28, y, "New best", GOLD);
        }
    }
    shadowed(&mut c, f, Face::Belleza, hf * 0.027, cx, hf * 0.92, "Cross / Enter: back to the title", DIM);
    c
}

/// The records file's path in the settings folder.
pub fn records_in(dir: &Path) -> PathBuf {
    dir.join("boss-rush.ini")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_difficulty_keeps_its_own_times() {
        let mut a = Best { total: 9000, ..Best::default() };
        a.splits[0] = 700;
        a.splits[11] = 1200;
        let b = Best { total: 12000, ..Best::default() };
        let t = with_best(&with_best("", Level::Normal, &a), Level::Hard, &b);
        assert_eq!(parse(&t, Level::Normal), a);
        assert_eq!(parse(&t, Level::Hard), b);
        assert_eq!(parse(&t, Level::Easy), Best::default());
        let faster = Best { total: 8000, ..a };
        let t = with_best(&t, Level::Normal, &faster);
        assert_eq!(parse(&t, Level::Normal), faster);
        assert_eq!(parse(&t, Level::Hard), b);
        assert_eq!(t.lines().filter(|l| l.starts_with("normal_total")).count(), 1);
    }

    #[test]
    fn a_run_keeps_its_records() {
        let dir = std::env::temp_dir().join(format!("sor-rush-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = records_in(&dir);
        let run = |times: u32| {
            let mut r = BossRush::new(Handle::default());
            r.set_records(file.clone());
            r.start();
            assert!(r.on() && r.banner().is_none());
            r.state().phase = Phase::Fight;
            r.frame(Some(Level::Normal), 0);
            assert_eq!(r.banner().unwrap().no, 1);
            {
                let mut s = r.state();
                s.splits = vec![times; BOSSES.len()];
                s.clock = times * BOSSES.len() as u32;
                s.phase = Phase::Done;
            }
            assert!(r.frame(Some(Level::Normal), 0), "the card takes the input");
            assert!(!r.state().leave);
            r.frame(Some(Level::Normal), btn::CROSS);
            assert!(r.state().leave);
            r.card().unwrap()
        };
        let first = run(600);
        assert!(first.before == 0 && first.splits.iter().all(|s| s.1));
        let slower = run(700);
        assert!(slower.before == 7200 && slower.splits.iter().all(|s| !s.1));
        let best = parse(&std::fs::read_to_string(&file).unwrap(), Level::Normal);
        assert_eq!((best.total, best.splits[3]), (7200, 600));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// `SOR_MENU_SHOTS=dir cargo test -p reforged boss_rush_shots -- --ignored`
    #[test]
    #[ignore]
    fn boss_rush_shots() {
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
        let b = Banner { name: BOSSES[1].name, no: 2, secs: 271, falls: 2, best: 90000, won: None };
        save(&paint_banner(&f, w, h, &b).0, "rush-banner.png");
        save(&paint_banner(&f, w, h, &Banner { won: Some((5007, 6000)), ..b }).0, "rush-banner-won.png");
        let splits = (0..BOSSES.len() as u32).map(|k| (4000 + 731 * k, k % 3 == 0)).collect();
        save(&paint_card(&f, w, h, &Card { total: 96249, falls: 3, level: "Normal", splits, before: 99000 }), "rush-card.png");
    }
}
