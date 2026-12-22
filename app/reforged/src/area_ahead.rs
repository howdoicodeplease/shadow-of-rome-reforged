//! Reads the areas that may come next while the current one is played, so
//! an area change finds everything ready: the game's own files (into the
//! system's file cache) and the texture packs' files for their textures
//! (decoded, `sor_mod::texpack`'s ahead thread).
//!
//! Which areas: `sor_machine::exits` (the live doors, the scripts' jumps,
//! the fights). Which files an area loads: `area_files.txt`, noted from
//! headless loads of every area. Everything runs on threads of their own
//! and only reads; a wrong guess costs a little reading. It starts once an
//! area has been played for a moment, so it never adds to a load.
//!
//! `SOR_AREA_CHANGE=0`: area changes as before all this ([`new_changes`]).
//! `SOR_AREA_AHEAD=0`: only the reading ahead off. `SOR_AREA_AHEAD_LOG=1`: says what it reads.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, OnceLock};
use std::time::Instant;

use sor_gs::regs::Tex0;
use sor_gs::tex::Texture;

/// Ticks of play in an area before the next ones are read.
const SETTLE: u32 = 90;
/// Ticks between two looks at what may come next.
const EVERY: u64 = 30;
/// The most areas read ahead at a time.
const AREAS: usize = 4;

/// `SOR_AREA_CHANGE=0` (tests): area changes the old way: no reading ahead,
/// hidden ticks only when one is due, the held picture let go as soon as the
/// new area plays, the loading card after 0.7 s.
pub(crate) fn new_changes() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_AREA_CHANGE").map_or(true, |v| v.trim() != "0"))
}

pub fn on() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| new_changes() && std::env::var("SOR_AREA_AHEAD").map_or(true, |v| v.trim() != "0"))
}

pub(crate) fn log() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("SOR_AREA_AHEAD_LOG").is_some())
}

/// The `IMAGE0` files with textures that loading `area` reads.
fn files_of(area: u16) -> &'static [u16] {
    static TABLE: OnceLock<HashMap<u16, Vec<u16>>> = OnceLock::new();
    TABLE.get_or_init(|| parse(include_str!("area_files.txt"))).get(&area).map_or(&[], |v| v.as_slice())
}

/// Lines of `area(hex): file file ...`; `#` starts a comment.
fn parse(text: &str) -> HashMap<u16, Vec<u16>> {
    text.lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| {
            let (a, f) = l.split_once(':')?;
            Some((u16::from_str_radix(a.trim(), 16).ok()?, f.split_whitespace().filter_map(|v| v.parse().ok()).collect()))
        })
        .collect()
}

/// The files of each of `areas`, the most wanted area's first.
fn files_for(areas: &[u16]) -> Vec<Vec<u16>> {
    areas.iter().take(AREAS).map(|a| files_of(*a).to_vec()).filter(|v| !v.is_empty()).collect()
}

/// One of each list in turn: the guesses are about equally likely, and the
/// memory for what is read ahead may not hold them all.
fn in_turn<T>(lists: Vec<Vec<T>>) -> Vec<T> {
    let mut its: Vec<_> = lists.into_iter().map(Vec::into_iter).collect();
    let mut out = Vec::new();
    loop {
        let n = out.len();
        out.extend(its.iter_mut().filter_map(Iterator::next));
        if out.len() == n {
            return out;
        }
    }
}

/// One file's textures as the renderer asks the packs for them.
fn textures(path: &Path) -> Vec<Texture> {
    sor_extract::textures::of_file(path)
        .into_iter()
        .map(|i| Texture { id: i.id, width: i.width, height: i.height, texels: i.texels, tex0: Tex0(0) })
        .collect()
}

/// The reader thread: file lists in (the newest one counts), all their
/// textures out.
fn reader(game: PathBuf, jobs: Receiver<Vec<Vec<u16>>>, out: Sender<Vec<Texture>>) {
    // The files of the latest list, decoded.
    let mut kept: HashMap<u16, Arc<Vec<Texture>>> = HashMap::new();
    let mut next = None;
    loop {
        let Some(mut want) = next.take().or_else(|| jobs.recv().ok()) else { return };
        while let Ok(newer) = jobs.try_recv() {
            want = newer;
        }
        let t = Instant::now();
        kept.retain(|f, _| want.iter().flatten().any(|w| w == f));
        for f in want.iter().flatten() {
            if let Ok(newer) = jobs.try_recv() {
                next = Some(newer);
                break;
            }
            kept.entry(*f).or_insert_with(|| Arc::new(textures(&game.join("IMAGE0").join(format!("{f:04}.bin")))));
        }
        if next.is_some() {
            continue;
        }
        let all: Vec<Texture> = in_turn(want.iter().map(|a| a.iter().filter_map(|f| kept.get(f)).flat_map(|v| v.iter().cloned()).collect()).collect());
        if log() {
            eprintln!("area ahead: read {} files, {} textures in {:.0} ms", kept.len(), all.len(), t.elapsed().as_secs_f64() * 1000.0);
        }
        if out.send(all).is_err() {
            return;
        }
    }
}

pub(crate) struct AreaAhead {
    /// The reader; None: off or it could not start.
    link: Option<(Sender<Vec<Vec<u16>>>, Receiver<Vec<Texture>>)>,
    /// Ticks in play in this area so far.
    area: Option<u16>,
    played: u32,
    /// The areas asked for last.
    asked: Vec<u16>,
}

impl AreaAhead {
    /// `game`: the installed game's folder.
    pub(crate) fn new(game: PathBuf) -> AreaAhead {
        let link = (on() && game.join("IMAGE0").is_dir())
            .then(|| {
                let (tx, jobs) = channel();
                let (out, rx) = channel();
                std::thread::Builder::new().name("next areas".into()).spawn(move || reader(game, jobs, out)).ok()?;
                Some((tx, rx))
            })
            .flatten();
        AreaAhead { link, area: None, played: 0, asked: Vec::new() }
    }

    /// Once a game tick: looks at what may come next now and then.
    pub(crate) fn tick(&mut self, m: &sor_machine::Machine, tick: u64) {
        let Some((tx, _)) = &self.link else { return };
        let here = sor_machine::exits::here(m).filter(|_| {
            let t = sor_machine::transition::travel(m);
            t.in_area && !t.covered && !t.movie
        });
        let Some((area, _)) = here else {
            self.played = 0;
            return;
        };
        if self.area != Some(area) {
            self.area = Some(area);
            self.played = 0;
        }
        self.played = self.played.saturating_add(1);
        if self.played < SETTLE || !tick.is_multiple_of(EVERY) {
            return;
        }
        let next = sor_machine::exits::next_areas(m);
        if next == self.asked {
            return;
        }
        if log() {
            eprintln!("area ahead: in {area:03x}, next may be {}", next.iter().map(|a| format!("{a:03x}")).collect::<Vec<_>>().join(" "));
        }
        if tx.send(files_for(&next)).is_ok() {
            self.asked = next;
        }
    }

    /// The newest textures read, for the renderer's packs.
    pub(crate) fn take(&mut self) -> Option<Vec<Texture>> {
        self.link.as_ref()?.1.try_iter().last()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_covers_the_story() {
        let t = parse(include_str!("area_files.txt"));
        assert!(t.len() > 100, "{}", t.len());
        assert!(t.values().all(|v| !v.is_empty() && v.iter().all(|f| *f < 622)));
        for a in [0x10u16, 0x20, 0x40, 0x41, 0x61, 0x70, 0x71] {
            assert!(!files_of(a).is_empty(), "{a:03x}");
        }
    }

    #[test]
    fn files_by_area_and_textures_in_turn() {
        assert_eq!(files_for(&[0x41, 0x40]), vec![files_of(0x41).to_vec(), files_of(0x40).to_vec()]);
        assert_eq!(in_turn(vec![vec![1, 2, 3], vec![], vec![10]]), vec![1, 10, 2, 3]);
        assert!(files_for(&[0xfff0]).is_empty());
    }
}
