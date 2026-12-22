//! Loading screens with a picture and a fact about ancient Rome.
//!
//! Whenever the game is loading for a while (starting a game, the first
//! area's textures, an area change behind seamless travel or the original
//! black "Now Loading" screen), the window shows a 16:9 card instead of a
//! frozen picture or black: a painting or drawing of Rome on the left, a
//! short historical fact on the right, and "Loading" with moving dots.
//! Short loads (under `SHOW_AFTER`) show nothing, so quick area hops do
//! not flash.
//!
//! The pictures are files in `mods\loading-pictures\` (PNG, any size and
//! shape: they are fitted, never stretched). `pictures.txt` there gives
//! each one a caption (`name = caption`); anyone can add their own. A fact
//! names the pictures that fit it, best first, and falls back to any
//! general picture, then to no picture at all.
//!
//! The facts are short and checked against the ancient sources and
//! standard references (each is a well-attested fact; numbers are given
//! as estimates where historians give estimates).
//!
//! F1 > Game "Loading screen facts" (`display.ini` `loading_facts`).

use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use crate::ui::{rgb, Canvas, Face, Fonts, Rgba};

/// The folder (under the game folder) the pictures come from.
pub const FOLDER: &str = "mods/loading-pictures";

/// A load must last this long before the card shows (an area change
/// takes well under this: the last picture stays up instead).
const SHOW_AFTER: Duration = Duration::from_millis(2000);
/// The same with `SOR_AREA_CHANGE=0`.
const SHOW_AFTER_OLD: Duration = Duration::from_millis(700);
/// Fade in / out times.
const FADE_IN: f32 = 0.25;
const FADE_OUT: f32 = 0.35;
/// Hard limits: the card never stays longer than this in one go (a
/// stuck loading signal must not hide the game). Starting a game can
/// take longer (the first area's textures), its card ends by itself.
const MAX_SHOWN: Duration = Duration::from_secs(20);
const MAX_SHOWN_START: Duration = Duration::from_secs(70);
/// A long load moves on to the next fact after this long.
const NEXT_FACT: Duration = Duration::from_secs(12);

const INK: Rgba = rgb(0xf3ecdf, 1.0);
const FAINT: Rgba = rgb(0xbfae92, 0.85);
const GOLD: Rgba = rgb(0xe0b25c, 1.0);

/// One fact: a topic heading, the text and the pictures that fit it.
pub struct Fact {
    pub topic: &'static str,
    pub text: &'static str,
    pub pictures: &'static [&'static str],
}

/// Pictures any fact may use when none of its own is there.
const GENERAL: &[&str] = &["ancientrome", "spqr", "forum", "colosseum"];

/// Captions for the pictures that ship (`pictures.txt` can add or change
/// them).
const CAPTIONS: &[(&str, &str)] = &[
    ("pollice", "Jean-Léon Gérôme, Pollice Verso (1872)"),
    ("avecaesar", "Jean-Léon Gérôme, Ave Caesar! Morituri te salutant (1859)"),
    ("caesar", "Jean-Léon Gérôme, The Death of Caesar (1859-67)"),
    ("pantheon", "Giovanni Paolo Panini, Interior of the Pantheon (c. 1734)"),
    ("ancientrome", "Giovanni Paolo Panini, Ancient Rome (1757)"),
    ("actium", "Laureys a Castro, The Battle of Actium (1672)"),
    ("aqueduct", "Hubert Robert, The Pont du Gard (1786)"),
    ("baths", "Lawrence Alma-Tadema, The Baths of Caracalla (1899)"),
    ("pompeii", "Karl Bryullov, The Last Day of Pompeii (1830-33)"),
    ("varus", "Otto Albert Koch, The Battle of the Teutoburg Forest (1909)"),
    ("vercingetorix", "Lionel Royer, Vercingetorix Throws Down His Arms at the Feet of Julius Caesar (1899)"),
    ("colosseum", "Giovanni Paolo Panini, View of the Colosseum (1747)"),
    ("spartacus", "Hermann Vogel, The Death of Spartacus (1882)"),
];

pub const FACTS: &[Fact] = &[
    Fact { topic: "The Colosseum", text: "Its real name was the Flavian Amphitheatre. Emperor Vespasian began it around AD 70, and his son Titus opened it in AD 80.", pictures: &["colosseum", "avecaesar"] },
    Fact { topic: "The Colosseum", text: "The historian Cassius Dio wrote that Titus opened the Colosseum with games lasting 100 days, in which some 9,000 animals were killed.", pictures: &["avecaesar", "colosseum"] },
    Fact { topic: "The Colosseum", text: "It held an estimated 50,000 spectators. Most of its 80 arches at ground level were numbered entrances, so the crowd could find its way in.", pictures: &["colosseum"] },
    Fact { topic: "The Colosseum", text: "A huge awning, the velarium, could be pulled over the seats to shade the crowd. Sailors from the fleet are said to have worked its ropes.", pictures: &["colosseum", "avecaesar"] },
    Fact { topic: "The Colosseum", text: "Under the arena floor lay the hypogeum, a maze of tunnels and cages. Lifts raised animals and scenery up through trapdoors into the arena.", pictures: &["avecaesar", "colosseum"] },
    Fact { topic: "Gladiators", text: "Gladiators fought in set types. The murmillo wore a crested helmet and carried a large shield; the retiarius fought with a net and a trident.", pictures: &["pollice", "gladiator"] },
    Fact { topic: "Gladiators", text: "Not every gladiator was a slave. Free men could sign up too, swearing an oath to be \"burned, bound, beaten and killed by the sword\".", pictures: &["avecaesar", "gladiator"] },
    Fact { topic: "Gladiators", text: "Pliny the Elder called gladiators \"barley men\". Bones from a gladiator cemetery at Ephesus show a diet of mostly grain and beans.", pictures: &["pollice", "gladiator"] },
    Fact { topic: "Gladiators", text: "Romans spoke of \"pollice verso\", the turned thumb, when the crowd called for a death. No ancient source says which way the thumb pointed.", pictures: &["pollice", "gladiator"] },
    Fact { topic: "Gladiators", text: "A gladiator who was granted his freedom received a wooden sword, the rudis.", pictures: &["pollice", "gladiator"] },
    Fact { topic: "Gladiators", text: "Most fights did not end in death. Gladiators were costly to train and keep, and a loser who had fought well was often spared.", pictures: &["pollice", "avecaesar", "gladiator"] },
    Fact { topic: "Spartacus", text: "In 73 BC the Thracian gladiator Spartacus broke out of a gladiator school at Capua. His army of slaves beat several Roman armies before Crassus crushed it in 71 BC.", pictures: &["spartacus", "gladiator"] },
    Fact { topic: "Commodus", text: "Emperor Commodus, who ruled from AD 180 to 192, fought in the arena as a gladiator himself, to the disgust of the Senate.", pictures: &["pollice", "colosseum"] },
    Fact { topic: "The Ides of March", text: "Julius Caesar was stabbed to death on the Ides of March, 15 March 44 BC, at a meeting of the Senate in the Curia of Pompey.", pictures: &["caesar", "forum"] },
    Fact { topic: "The Ides of March", text: "Suetonius writes that more than sixty men were in the plot against Caesar, and that he was stabbed 23 times.", pictures: &["caesar", "forum"] },
    Fact { topic: "Julius Caesar", text: "Caesar's calendar of 46 BC gave the year 365 days and a leap day every fourth year. To catch up with the seasons, the year 46 BC lasted 445 days.", pictures: &["ancientrome", "spqr"] },
    Fact { topic: "Julius Caesar", text: "The month of July is named after Julius Caesar. Before, it was Quintilis, the \"fifth month\", because the oldest Roman year began in March.", pictures: &["caesar", "spqr"] },
    Fact { topic: "The Siege of Alesia", text: "In 52 BC Caesar trapped the Gallic leader Vercingetorix in Alesia behind two rings of walls, one facing the town and one facing the army that came to save it.", pictures: &["vercingetorix", "legion"] },
    Fact { topic: "Octavianus", text: "Octavian was 18 when Caesar's will made him his adopted son and heir. He went on to become Rome's first emperor, Augustus.", pictures: &["caesar", "spqr"] },
    Fact { topic: "Agrippa", text: "Marcus Agrippa, Octavian's lifelong friend, commanded the fleet that defeated Antony and Cleopatra at Actium in 31 BC.", pictures: &["actium", "sea"] },
    Fact { topic: "Agrippa", text: "Agrippa built the first Pantheon. Hadrian rebuilt it, but kept Agrippa's name on the front: M·AGRIPPA·L·F·COS·TERTIVM·FECIT.", pictures: &["pantheon"] },
    Fact { topic: "Augustus", text: "In 27 BC the Senate gave Octavian the name Augustus, \"the revered one\". The month of August was later named after him.", pictures: &["ancientrome", "spqr"] },
    Fact { topic: "The Pantheon", text: "Finished under Hadrian around AD 125, the Pantheon's dome is 43 metres across. It is still the largest unreinforced concrete dome in the world.", pictures: &["pantheon"] },
    Fact { topic: "The Pantheon", text: "The only daylight inside the Pantheon comes through the oculus, a round opening about 8 metres wide at the top of the dome. Rain falls straight in.", pictures: &["pantheon"] },
    Fact { topic: "The Legions", text: "A legion had roughly 5,000 men, all Roman citizens. A century, despite its name, usually had about 80.", pictures: &["varus", "vercingetorix", "legion"] },
    Fact { topic: "The Legions", text: "Each legion carried an eagle standard, the aquila. Losing it was a disgrace: Augustus spent years winning back the eagles Crassus lost at Carrhae in 53 BC.", pictures: &["varus", "legion"] },
    Fact { topic: "The Legions", text: "In AD 9 three legions under Varus were wiped out in the Teutoburg Forest. Suetonius says Augustus cried: \"Quinctilius Varus, give me back my legions!\"", pictures: &["varus", "legion"] },
    Fact { topic: "The Legions", text: "The legionary's javelin, the pilum, had a long, thin iron shank that could bend on impact, so the enemy could not throw it back.", pictures: &["vercingetorix", "varus", "legion"] },
    Fact { topic: "The Legions", text: "On campaign, a Roman army built a fortified camp with a ditch and a rampart at the end of every day's march.", pictures: &["varus", "vercingetorix", "legion"] },
    Fact { topic: "Aqueducts", text: "By the 3rd century AD, eleven aqueducts brought fresh water into the city of Rome.", pictures: &["aqueduct"] },
    Fact { topic: "Aqueducts", text: "The Pont du Gard carried an aqueduct about 50 km to the city of Nîmes. Over the whole way, the water channel drops only about 12 metres.", pictures: &["aqueduct"] },
    Fact { topic: "Roads", text: "The Via Appia was begun in 312 BC by the censor Appius Claudius Caecus. It first ran from Rome to Capua, and was later extended to Brundisium.", pictures: &["ancientrome", "road"] },
    Fact { topic: "Roads", text: "At its height the empire had more than 80,000 km of paved roads, with milestones counting off the miles along the way.", pictures: &["ancientrome", "road"] },
    Fact { topic: "Roman Concrete", text: "Roman concrete mixed lime with volcanic ash. Harbour walls built with it have stood in seawater for 2,000 years.", pictures: &["pantheon", "ancientrome", "road"] },
    Fact { topic: "Chariot Races", text: "The Circus Maximus, Rome's chariot-racing track, could seat an estimated 150,000 people, far more than the Colosseum.", pictures: &["ancientrome", "circus"] },
    Fact { topic: "Chariot Races", text: "Charioteers raced for four teams: the Reds, Whites, Blues and Greens. Fans were fiercely loyal to their colour.", pictures: &["ancientrome", "circus"] },
    Fact { topic: "Chariot Races", text: "The charioteer Gaius Appuleius Diocles won 1,462 races in the 2nd century AD, and retired with almost 36 million sesterces.", pictures: &["ancientrome", "circus"] },
    Fact { topic: "The Baths", text: "The Baths of Caracalla, opened around AD 216, had hot, warm and cold halls, a swimming pool, gardens and two libraries.", pictures: &["baths"] },
    Fact { topic: "The Baths", text: "Instead of soap, Romans rubbed oil into their skin and scraped it off with a curved metal tool, the strigil.", pictures: &["baths"] },
    Fact { topic: "Pompeii", text: "When Vesuvius erupted in AD 79, Pompeii was buried under metres of ash and pumice. Digging there began in 1748.", pictures: &["pompeii"] },
    Fact { topic: "Pompeii", text: "The walls of Pompeii are covered in ancient graffiti, from election slogans to jokes and love notes.", pictures: &["pompeii"] },
    Fact { topic: "SPQR", text: "SPQR stands for Senatus Populusque Romanus, \"the Senate and People of Rome\".", pictures: &["spqr", "ancientrome", "forum"] },
    Fact { topic: "Food", text: "Garum, a sauce made from fermented fish, was the favourite seasoning in Roman kitchens.", pictures: &["ancientrome", "baths"] },
    Fact { topic: "The City", text: "By the time of Augustus, Rome had perhaps a million people, probably more than any other city in the world.", pictures: &["ancientrome", "forum"] },
];

/// A picture on disk.
#[derive(Clone)]
struct Pic {
    path: PathBuf,
    caption: String,
}

/// What to paint: a fact and its picture, at a window size.
#[derive(Clone)]
struct Job {
    fact: usize,
    pic: Option<Pic>,
    w: u32,
    h: u32,
}

/// The loading card (see the module notes).
pub struct LoadingCard {
    pics: Vec<(String, Pic)>,
    order: Vec<usize>,
    next: usize,
    /// The fact painted (or being painted) for the next load.
    fact: usize,
    /// Painted cards: (fact, w, h, RGBA8 premultiplied).
    ready: Option<(usize, u32, u32, Vec<u8>)>,
    painting: Option<(usize, u32, u32, mpsc::Receiver<Vec<u8>>)>,
    /// Loading since, and when the card became wanted / unwanted.
    since: Option<Instant>,
    alpha: f32,
    last: Instant,
    shown_since: Option<Instant>,
    /// The bottom line ("Loading", "Starting new game").
    label: &'static str,
    dots: u32,
    /// The big card was uploaded for this (fact, w, h).
    uploaded: Option<(usize, u32, u32)>,
    small_painted: Option<(u32, u32, &'static str, u32)>,
    /// Up too long (`MAX_SHOWN`): hidden until the loading signal drops.
    expired: bool,
    fonts: Fonts,
}

impl LoadingCard {
    pub fn new(game_dir: &Path) -> LoadingCard {
        let pics = find_pictures(&game_dir.join(FOLDER));
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(1);
        let order = shuffled(FACTS.len(), seed);
        println!("reforged: loading screens: {} facts, {} pictures", FACTS.len(), pics.len());
        LoadingCard {
            pics,
            fact: order[0],
            order,
            next: 1,
            ready: None,
            painting: None,
            since: None,
            alpha: 0.0,
            last: Instant::now(),
            shown_since: None,
            label: "Loading",
            dots: 0,
            uploaded: None,
            small_painted: None,
            expired: false,
            fonts: Fonts::new(),
        }
    }

    /// Each frame: whether the game is loading now (and what to call it).
    /// `instant`: show at once (a load known to be long, like starting
    /// a game) instead of after `SHOW_AFTER`.
    pub fn update(&mut self, enabled: bool, loading: Option<&'static str>, instant: bool, w: u32, h: u32) {
        let now = Instant::now();
        let dt = now.duration_since(self.last).as_secs_f32().min(0.1);
        self.last = now;
        self.poll();
        let mut loading = loading.filter(|_| enabled);
        if loading.is_none() {
            self.expired = false;
        } else if let Some(since) = self.since {
            let max = if instant { MAX_SHOWN_START } else { MAX_SHOWN };
            if now.duration_since(since) >= max {
                if !self.expired {
                    println!("reforged: loading card: still loading after {} s, hiding it", max.as_secs());
                }
                self.expired = true;
            }
        }
        if self.expired {
            loading = None;
        }
        match loading {
            Some(l) => {
                self.label = l;
                let since = *self.since.get_or_insert(now);
                let due = instant || now.duration_since(since) >= if crate::area_ahead::new_changes() { SHOW_AFTER } else { SHOW_AFTER_OLD };
                let have = self.ready.as_ref().is_some_and(|r| r.0 == self.fact && r.1 == w && r.2 == h);
                if due && have {
                    self.shown_since.get_or_insert(now);
                    self.alpha = (self.alpha + dt / FADE_IN).min(1.0);
                }
                // A long load: on to another fact (painted meanwhile).
                if self.shown_since.is_some_and(|s| now.duration_since(s) >= NEXT_FACT) {
                    let following = self.order[self.next % self.order.len()];
                    if self.ready.as_ref().is_some_and(|r| r.0 == following) {
                        self.fact = following;
                        self.next += 1;
                        self.shown_since = Some(now);
                    } else {
                        self.want(following, w, h);
                    }
                }
            }
            None => {
                if !self.expired {
                    self.since = None;
                }
                self.alpha = (self.alpha - dt / FADE_OUT).max(0.0);
                if self.alpha == 0.0 && self.shown_since.take().is_some() {
                    // Shown: the next load gets the next fact.
                    self.fact = self.order[self.next % self.order.len()];
                    self.next += 1;
                    if self.next % self.order.len() == 0 {
                        self.order = shuffled(FACTS.len(), self.next as u64 * 7919 + self.fact as u64);
                    }
                }
            }
        }
        // Keep the next card painted for the window, ready to show (and
        // repaint a shown one when the window changes size).
        let size_ok = self.uploaded.is_some_and(|u| u.1 == w && u.2 == h);
        if enabled && (self.shown_since.is_none() || !size_ok) {
            self.want(self.fact, w, h);
        }
        if self.since.is_some() {
            self.dots = since_ms(self.since) / 300 % 4;
        }
    }

    /// Opacity of the card now (0 = hidden).
    pub fn alpha(&self) -> f32 {
        self.alpha
    }

    fn want(&mut self, fact: usize, w: u32, h: u32) {
        if w == 0 || h == 0 {
            return;
        }
        if self.ready.as_ref().is_some_and(|r| r.0 == fact && r.1 == w && r.2 == h) {
            return;
        }
        if self.painting.as_ref().is_some_and(|p| p.0 == fact && p.1 == w && p.2 == h) {
            return;
        }
        if self.painting.is_some() {
            // One at a time; asked again next frame.
            return;
        }
        let job = Job { fact, pic: self.picture_for(fact), w, h };
        let (tx, rx) = mpsc::channel();
        let spawned = std::thread::Builder::new().name("loading card".into()).spawn(move || {
            let c = paint_card(&Fonts::new(), &job);
            let _ = tx.send(c.bytes());
        });
        if spawned.is_ok() {
            self.painting = Some((fact, w, h, rx));
        }
    }

    fn poll(&mut self) {
        let Some((fact, w, h, rx)) = &self.painting else { return };
        match rx.try_recv() {
            Ok(bytes) => {
                let (fact, w, h) = (*fact, *w, *h);
                self.ready = Some((fact, w, h, bytes));
                self.painting = None;
            }
            Err(mpsc::TryRecvError::Empty) => {}
            Err(mpsc::TryRecvError::Disconnected) => self.painting = None,
        }
    }

    fn picture_for(&self, fact: usize) -> Option<Pic> {
        let f = &FACTS[fact];
        let find = |k: &str| self.pics.iter().find(|(n, _)| n == k).map(|(_, p)| p.clone());
        f.pictures
            .iter()
            .chain(GENERAL)
            .find_map(|k| find(k))
            .or_else(|| self.pics.get(fact % self.pics.len().max(1)).map(|(_, p)| p.clone()))
    }

    /// The big card to upload, when it changed: (w, h, premultiplied
    /// RGBA8). Window-sized, at (0, 0).
    pub fn take_upload(&mut self) -> Option<(u32, u32, &[u8])> {
        let r = self.ready.as_ref()?;
        if r.0 != self.fact || self.alpha <= 0.0 && self.shown_since.is_none() {
            return None;
        }
        let key = (r.0, r.1, r.2);
        if self.uploaded == Some(key) {
            return None;
        }
        self.uploaded = Some(key);
        Some((r.1, r.2, &r.3))
    }

    /// The moving "Loading..." line, when it changed: (canvas, x, y).
    pub fn paint_label(&mut self, w: u32, h: u32) -> Option<(Canvas, u32, u32)> {
        let key = (w, h, self.label, self.dots);
        if self.small_painted == Some(key) {
            return None;
        }
        self.small_painted = Some(key);
        let r = safe_rect(w as f32, h as f32);
        let size = r[3] * 0.032;
        let (cw, ch) = ((size * 22.0).ceil() as u32, (size * 1.8).ceil() as u32);
        let mut c = Canvas::new(cw, ch);
        let f = &self.fonts;
        let text_w = Canvas::measure(f, Face::Cinzel, size, self.label);
        let dot_r = size * 0.11;
        let right = cw as f32 - dot_r * 12.0;
        c.text(f, Face::Cinzel, size, right - text_w - size * 0.4, size * 1.25, self.label, INK);
        for i in 0..3u32 {
            let col = if i < self.dots { GOLD } else { [GOLD[0], GOLD[1], GOLD[2], 0.25] };
            c.ellipse(right + dot_r * (1.5 + i as f32 * 3.2), size * 0.95, dot_r, dot_r, col);
        }
        let x = (r[0] + r[2] * 0.955 - cw as f32).max(0.0) as u32;
        let y = (r[1] + r[3] * 0.93 - ch as f32 * 0.8).max(0.0) as u32;
        Some((c, x, y))
    }
}

fn since_ms(s: Option<Instant>) -> u32 {
    s.map(|s| s.elapsed().as_millis() as u32).unwrap_or(0)
}

/// A shuffled order of 0..n (xorshift, no crate needed).
fn shuffled(n: usize, seed: u64) -> Vec<usize> {
    let mut v: Vec<usize> = (0..n).collect();
    let mut s = seed | 1;
    for i in (1..n).rev() {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        v.swap(i, (s % (i as u64 + 1)) as usize);
    }
    v
}

/// The pictures in the folder, with captions from `pictures.txt` (or the
/// built-in ones).
fn find_pictures(dir: &Path) -> Vec<(String, Pic)> {
    let mut captions: Vec<(String, String)> = CAPTIONS.iter().map(|(k, c)| (k.to_string(), c.to_string())).collect();
    if let Ok(t) = std::fs::read_to_string(dir.join("pictures.txt")) {
        for line in t.lines() {
            let line = line.trim();
            if line.starts_with('#') {
                continue;
            }
            if let Some((k, c)) = line.split_once('=') {
                let k = k.trim().to_ascii_lowercase();
                captions.retain(|(n, _)| *n != k);
                captions.push((k, c.trim().to_string()));
            }
        }
    }
    let mut out = Vec::new();
    let Ok(rd) = std::fs::read_dir(dir) else { return out };
    for e in rd.flatten() {
        let p = e.path();
        if !p.extension().is_some_and(|x| x.eq_ignore_ascii_case("png")) {
            continue;
        }
        let Some(stem) = p.file_stem().and_then(|s| s.to_str()) else { continue };
        let key = stem.to_ascii_lowercase();
        let caption = captions.iter().find(|(n, _)| *n == key).map(|(_, c)| c.clone()).unwrap_or_default();
        out.push((key, Pic { path: p, caption }));
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

fn read_png(p: &Path) -> Option<(Vec<[f32; 4]>, u32, u32)> {
    let f = std::fs::File::open(p).ok()?;
    let mut dec = png::Decoder::new(std::io::BufReader::new(f));
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut r = dec.read_info().ok()?;
    let mut buf = vec![0; r.output_buffer_size()?];
    let info = r.next_frame(&mut buf).ok()?;
    let (w, h) = (info.width, info.height);
    let k = 1.0 / 255.0;
    let px: Vec<[f32; 4]> = match info.color_type {
        png::ColorType::Rgba => buf[..(w * h * 4) as usize]
            .chunks(4)
            .map(|c| {
                let a = f32::from(c[3]) * k;
                [f32::from(c[0]) * k * a, f32::from(c[1]) * k * a, f32::from(c[2]) * k * a, a]
            })
            .collect(),
        png::ColorType::Rgb => {
            buf[..(w * h * 3) as usize].chunks(3).map(|c| [f32::from(c[0]) * k, f32::from(c[1]) * k, f32::from(c[2]) * k, 1.0]).collect()
        }
        _ => return None,
    };
    Some((px, w, h))
}

/// A small copy (box filter) for the blurred backdrop.
fn shrink(px: &[[f32; 4]], w: u32, h: u32, tw: u32, th: u32) -> Vec<[f32; 4]> {
    let mut out = vec![[0.0f32; 4]; (tw * th) as usize];
    for ty in 0..th {
        for tx in 0..tw {
            let (x0, x1) = (tx * w / tw, ((tx + 1) * w / tw).max(tx * w / tw + 1).min(w));
            let (y0, y1) = (ty * h / th, ((ty + 1) * h / th).max(ty * h / th + 1).min(h));
            let mut s = [0.0f32; 4];
            let mut n: f32 = 0.0;
            for y in (y0..y1).step_by(2) {
                for x in (x0..x1).step_by(2) {
                    let p = px[(y * w + x) as usize];
                    for i in 0..4 {
                        s[i] += p[i];
                    }
                    n += 1.0;
                }
            }
            out[(ty * tw + tx) as usize] = s.map(|v| v / n.max(1.0));
        }
    }
    out
}

/// The 16:9 rectangle in the middle of the window where the card's
/// content goes (x, y, w, h).
fn safe_rect(w: f32, h: f32) -> [f32; 4] {
    let a = 16.0 / 9.0;
    if w / h > a {
        let rw = h * a;
        [(w - rw) / 2.0, 0.0, rw, h]
    } else {
        let rh = w / a;
        [0.0, (h - rh) / 2.0, w, rh]
    }
}

/// Greedy word wrap.
fn wrap(f: &Fonts, face: Face, size: f32, text: &str, width: f32) -> Vec<String> {
    let mut out = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        let next = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
        if !line.is_empty() && Canvas::measure(f, face, size, &next) > width {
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

/// Paints the whole card at the window size.
fn paint_card(f: &Fonts, job: &Job) -> Canvas {
    let (w, h) = (job.w.max(1), job.h.max(1));
    let (wf, hf) = (w as f32, h as f32);
    let mut c = Canvas::new(w, h);
    let pic = job.pic.as_ref().and_then(|p| read_png(&p.path).map(|r| (r, p.caption.clone())));
    // Backdrop: the picture blurred and darkened over the whole window
    // (cropped to cover, never stretched), or a warm dark gradient.
    c.rect_with(0.0, 0.0, wf, hf, |_, y| {
        let t = y / hf;
        [0.09 - t * 0.04, 0.065 - t * 0.03, 0.05 - t * 0.025, 1.0]
    });
    if let Some(((px, pw, ph), _)) = &pic {
        let (tw, th) = (20u32, ((20 * ph) / pw).max(1));
        let small = shrink(px, *pw, *ph, tw, th);
        let (sw, sh) = (tw as f32, th as f32);
        let scale = (wf / sw).max(hf / sh);
        let (dw, dh) = (sw * scale, sh * scale);
        c.image_part(&small, tw, th, [0.0, 0.0, sw, sh], [(wf - dw) / 2.0, (hf - dh) / 2.0, dw, dh], [0.32, 0.3, 0.28, 1.0]);
    }
    // A soft vignette.
    let (cx, cy) = (wf / 2.0, hf / 2.0);
    c.rect_with(0.0, 0.0, wf, hf, |x, y| {
        let d = (((x - cx) / wf).powi(2) + ((y - cy) / hf).powi(2)).sqrt();
        [0.0, 0.0, 0.0, ((d - 0.3) * 1.4).clamp(0.0, 0.6)]
    });
    let r = safe_rect(wf, hf);
    let [rx, ry, rw, rh] = r;
    let fact = &FACTS[job.fact];
    // Left: the picture, framed, as large as fits.
    let mut text_x = rx + rw * 0.1;
    let mut text_w = rw * 0.8;
    if let Some(((px, pw, ph), caption)) = &pic {
        let (bx, by, bw, bh) = (rx + rw * 0.05, ry + rh * 0.09, rw * 0.52, rh * 0.74);
        let s = (bw / *pw as f32).min(bh / *ph as f32);
        let (dw, dh) = (*pw as f32 * s, *ph as f32 * s);
        let (dx, dy) = (bx + (bw - dw) / 2.0, by + (bh - dh) / 2.0);
        let frame = (rh * 0.006).max(2.0);
        // Shadow, gold frame, then the picture.
        for i in 0..6 {
            let g = frame * (2.0 + i as f32 * 1.6);
            c.rrect(dx - g + frame * 2.0, dy - g + frame * 3.0, dw + 2.0 * g, dh + 2.0 * g, g, [0.0, 0.0, 0.0, 0.07]);
        }
        c.rect(dx - frame * 2.0, dy - frame * 2.0, dw + frame * 4.0, dh + frame * 4.0, [0.5, 0.37, 0.16, 1.0]);
        c.frame(dx - frame * 2.0, dy - frame * 2.0, dw + frame * 4.0, dh + frame * 4.0, frame * 0.6, [0.88, 0.7, 0.36, 1.0]);
        c.rect(dx - frame * 0.6, dy - frame * 0.6, dw + frame * 1.2, dh + frame * 1.2, [0.18, 0.12, 0.05, 1.0]);
        c.image_part(px, *pw, *ph, [0.0, 0.0, *pw as f32, *ph as f32], [dx, dy, dw, dh], [1.0, 1.0, 1.0, 1.0]);
        if !caption.is_empty() {
            let cs = rh * 0.019;
            let lines = wrap(f, Face::Belleza, cs, caption, bw);
            for (i, l) in lines.iter().take(2).enumerate() {
                c.text_centred(f, Face::Belleza, cs, bx + bw / 2.0, dy + dh + frame * 3.0 + cs * 1.5 + i as f32 * cs * 1.3, l, FAINT);
            }
        }
        text_x = rx + rw * 0.62;
        text_w = rw * 0.33;
    }
    // Right: the fact.
    let small = rh * 0.024;
    let head = rh * 0.052;
    let body = rh * 0.034;
    let lines = wrap(f, Face::Belleza, body, fact.text, text_w);
    let block = small * 1.6 + head * 1.4 + rh * 0.04 + lines.len() as f32 * body * 1.38;
    let mut y = ry + (rh * 0.46 - block / 2.0).max(rh * 0.08);
    y += small;
    c.text(f, Face::Cinzel, small, text_x, y, "DID YOU KNOW?", GOLD);
    y += small * 0.6 + head * 1.2;
    let topic_lines = wrap(f, Face::Cinzel, head, fact.topic, text_w);
    for l in &topic_lines {
        c.text(f, Face::Cinzel, head, text_x, y, l, INK);
        y += head * 1.2;
    }
    y -= head * 0.75;
    c.rect(text_x, y, text_w * 0.35, (rh * 0.0025).max(1.0), [GOLD[0], GOLD[1], GOLD[2], 0.7]);
    y += rh * 0.04 + body * 0.6;
    for l in &lines {
        c.text(f, Face::Belleza, body, text_x, y, l, INK);
        y += body * 1.38;
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_fact_fits_and_reads_well() {
        for f in FACTS {
            assert!(f.text.len() <= 190, "too long: {}", f.text);
            assert!(!f.pictures.is_empty());
            assert!(f.text.ends_with('.') || f.text.ends_with('"') || f.text.ends_with('\u{201d}'), "{}", f.text);
        }
        let mut s = shuffled(FACTS.len(), 42);
        s.sort();
        assert_eq!(s, (0..FACTS.len()).collect::<Vec<_>>());
    }

    #[test]
    fn card_is_16_by_9_inside_any_window() {
        for (w, h) in [(1920.0, 1080.0), (3440.0, 1440.0), (1280.0, 1024.0), (5120.0, 1440.0)] {
            let r = safe_rect(w, h);
            assert!((r[2] / r[3] - 16.0 / 9.0).abs() < 1e-3);
            assert!(r[0] >= 0.0 && r[1] >= 0.0 && r[0] + r[2] <= w + 0.5 && r[1] + r[3] <= h + 0.5);
        }
    }

    /// A load shows the card only after `SHOW_AFTER`, fades it in, and
    /// fades it out once the load ends; a short load shows nothing.
    #[test]
    fn card_shows_only_for_long_loads() {
        let mut c = LoadingCard::new(Path::new("/nonexistent"));
        let (w, h) = (64, 36);
        let step = |c: &mut LoadingCard, l: Option<&'static str>, ms: u64| {
            for _ in 0..ms / 10 {
                std::thread::sleep(Duration::from_millis(10));
                c.update(true, l, false, w, h);
            }
        };
        step(&mut c, None, 300); // painted ahead of time
        assert!(c.ready.is_some());
        step(&mut c, Some("Loading"), 1200);
        assert_eq!(c.alpha(), 0.0, "short load: nothing shown");
        step(&mut c, None, 100);
        step(&mut c, Some("Loading"), 2500);
        assert!(c.alpha() > 0.9);
        assert!(c.take_upload().is_some());
        let first = c.fact;
        step(&mut c, None, 600);
        assert_eq!(c.alpha(), 0.0);
        assert_ne!(c.fact, first, "the next load gets another fact");
        // A stuck loading signal: hidden after MAX_SHOWN, until it drops.
        let mut stuck = LoadingCard::new(Path::new("/nonexistent"));
        step(&mut stuck, None, 300);
        step(&mut stuck, Some("Loading"), 2300);
        assert!(stuck.alpha() > 0.9);
        stuck.since = Some(Instant::now() - MAX_SHOWN);
        step(&mut stuck, Some("Loading"), 500);
        assert_eq!(stuck.alpha(), 0.0, "never longer than MAX_SHOWN");
        step(&mut stuck, None, 50);
        assert!(!stuck.expired);
        // Off: never shown.
        let mut off = LoadingCard::new(Path::new("/nonexistent"));
        for _ in 0..100 {
            std::thread::sleep(Duration::from_millis(10));
            off.update(false, Some("Loading"), true, w, h);
        }
        assert_eq!(off.alpha(), 0.0);
    }

    /// `SOR_LOADING_SHOTS=DIR [SOR_LOADING_PICTURES=DIR] [SOR_LOADING_SIZE=WxH]`:
    /// every fact's card as a PNG.
    #[test]
    fn loading_shots() {
        let Some(out) = std::env::var_os("SOR_LOADING_SHOTS") else { return };
        let out = PathBuf::from(out);
        std::fs::create_dir_all(&out).unwrap();
        let dir = std::env::var_os("SOR_LOADING_PICTURES").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(FOLDER));
        let pics = find_pictures(&dir);
        let (w, h) = std::env::var("SOR_LOADING_SIZE")
            .ok()
            .and_then(|s| s.split_once('x').and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?))))
            .unwrap_or((1920u32, 1080u32));
        let card = LoadingCard { pics, ..LoadingCard::new(Path::new("/nonexistent")) };
        let f = Fonts::new();
        for i in 0..FACTS.len() {
            let job = Job { fact: i, pic: card.picture_for(i), w, h };
            let c = paint_card(&f, &job);
            let mut lc = LoadingCard { label: "Loading", dots: 2, ..LoadingCard::new(Path::new("/nonexistent")) };
            let mut px = c.straight();
            if let Some((l, x, y)) = lc.paint_label(w, h) {
                let lp = l.straight();
                for ly in 0..l.h {
                    for lx in 0..l.w {
                        let o = ((ly * l.w + lx) * 4) as usize;
                        let d = (((y + ly) * w + x + lx) * 4) as usize;
                        let a = f32::from(lp[o + 3]) / 255.0;
                        for i in 0..3 {
                            px[d + i] = (f32::from(lp[o + i]) * a + f32::from(px[d + i]) * (1.0 - a)) as u8;
                        }
                    }
                }
            }
            let file = std::fs::File::create(out.join(format!("fact-{i:02}.png"))).unwrap();
            let mut enc = png::Encoder::new(std::io::BufWriter::new(file), w, h);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            enc.write_header().unwrap().write_image_data(&px).unwrap();
        }
    }
}
