//! More than ten saves: the save shelf.
//!
//! The game's card file holds ten save files. With the shelf on (the
//! host sets [`crate::pcsave::PcSave::shelf_root`]), a new playthrough
//! that finds all ten used does not ask which one to overwrite: the save
//! used longest ago moves to `<save folder>/shelf/<id>/` and the new one
//! takes its place. Load Game lists the shelf too; loading a shelved save
//! moves it back into a file of the card (a free one, else again the one
//! used longest ago, which moves to the shelf), and the game's own load
//! then reads it as usual.
//!
//! A shelf entry is the save file's bytes as the card holds them (data
//! with its own checksums, which do not depend on where it sits) and its
//! 48-byte index entry, plus the details and picture kept beside the
//! card. Moving a save back rewrites the index entry and the index's
//! checksums. Nothing here runs with the shelf off, so the game then
//! behaves as on the PS2 (the list asks which file to overwrite).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::pcsave::{self, SaveInfo};

/// The shelf's folder name inside the save folder.
pub const DIR: &str = "shelf";
/// The card file's path on the card.
pub const CARD_NODE: &str = "/BESLES-52950SOR/BESLES-52950SOR";

const DATA_AT: usize = 0x824;
const DATA_LEN: usize = 0x1380;
const INDEX_AT: usize = 0xcb24;
const ENTRY: usize = 48;
const FILES: u8 = 10;
/// `SVLD_INDEX_DATA::mSum` (byte sum of what comes before) and `mXor`
/// (xor of the 126 words before it).
const INDEX_SUM: usize = 0x1f8;
const INDEX_XOR: usize = 0x1fc;

/// A save on the shelf.
#[derive(Clone, Debug)]
pub struct Shelved {
    pub id: String,
    pub dir: PathBuf,
    /// Its index entry (level, play time, place).
    pub entry: Vec<u8>,
    pub info: Option<SaveInfo>,
}

impl Shelved {
    pub fn picture(&self) -> PathBuf {
        self.dir.join("picture.png")
    }
}

fn shelf_dir(root: &Path) -> PathBuf {
    root.join(DIR)
}

fn used(card: &[u8], f: u8) -> bool {
    card.get(INDEX_AT + usize::from(f) * ENTRY).is_some_and(|&b| b != 0)
}

/// Whether the card file is whole (holds all ten files and the index).
pub fn card_ok(card: &[u8]) -> bool {
    card.len() >= INDEX_AT + 0x200
}

/// The first free file of the card, if any.
pub fn free_file(card: &[u8]) -> Option<u8> {
    (0..FILES).find(|&f| !used(card, f))
}

/// The used file saved longest ago (by the details kept beside the card;
/// a file with none counts as oldest, then the lowest number).
pub fn oldest(root: &Path, card: &[u8]) -> Option<u8> {
    (0..FILES)
        .filter(|&f| used(card, f))
        .min_by_key(|&f| (pcsave::read_info(root, f).map_or(0, |i| i.time), f))
}

/// Copies file `f` of the card to a new shelf entry (with its details and
/// picture). The card is not changed.
pub fn put(root: &Path, card: &[u8], f: u8) -> io::Result<String> {
    if !card_ok(card) || f >= FILES || !used(card, f) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "no such save on the card"));
    }
    let shelf = shelf_dir(root);
    fs::create_dir_all(&shelf)?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    let mut n = 0u32;
    let (id, dir) = loop {
        let id = format!("{}-{}", now.as_secs(), n);
        let dir = shelf.join(&id);
        if !dir.exists() {
            break (id, dir);
        }
        n += 1;
    };
    let tmp = shelf.join(format!(".{id}.tmp"));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp)?;
    let at = DATA_AT + usize::from(f) * DATA_LEN;
    let e = INDEX_AT + usize::from(f) * ENTRY;
    let mut bytes = card[at..at + DATA_LEN].to_vec();
    bytes.extend_from_slice(&card[e..e + ENTRY]);
    fs::write(tmp.join("save.bin"), &bytes)?;
    if let Ok(t) = fs::read_to_string(pcsave::info_path(root, f, "ini")) {
        fs::write(tmp.join("info.ini"), t)?;
    }
    if let Ok(p) = fs::read(pcsave::info_path(root, f, "png")) {
        fs::write(tmp.join("picture.png"), p)?;
    }
    fs::rename(&tmp, &dir)?;
    Ok(id)
}

/// Every save on the shelf.
pub fn list(root: &Path) -> Vec<Shelved> {
    let mut v = Vec::new();
    let Ok(rd) = fs::read_dir(shelf_dir(root)) else { return v };
    for e in rd.flatten() {
        let id = e.file_name().to_string_lossy().into_owned();
        if id.starts_with('.') || !e.path().is_dir() {
            continue;
        }
        if let Some(s) = read(root, &id) {
            v.push(s);
        }
    }
    v.sort_by(|a, b| a.id.cmp(&b.id));
    v
}

fn read(root: &Path, id: &str) -> Option<Shelved> {
    let dir = shelf_dir(root).join(id);
    let bytes = fs::read(dir.join("save.bin")).ok()?;
    if bytes.len() != DATA_LEN + ENTRY || bytes[DATA_LEN] == 0 {
        return None;
    }
    let info = fs::read_to_string(dir.join("info.ini")).ok().map(|t| SaveInfo::parse_ini(0, &t));
    Some(Shelved { id: id.to_string(), dir, entry: bytes[DATA_LEN..].to_vec(), info })
}

/// Recomputes the index's checksums after an entry changed.
pub fn fix_index(card: &mut [u8]) {
    let ix = &mut card[INDEX_AT..INDEX_AT + 0x200];
    let sum = ix[..INDEX_SUM].iter().fold(0u32, |s, &b| s.wrapping_add(u32::from(b)));
    let xor = ix[..INDEX_XOR - 4]
        .chunks_exact(4)
        .fold(0u32, |s, w| s ^ u32::from_le_bytes([w[0], w[1], w[2], w[3]]));
    ix[INDEX_SUM..INDEX_SUM + 4].copy_from_slice(&sum.to_le_bytes());
    ix[INDEX_XOR..INDEX_XOR + 4].copy_from_slice(&xor.to_le_bytes());
}

/// Whether the index's checksums are right (as the game checks them).
pub fn index_ok(card: &[u8]) -> bool {
    if !card_ok(card) {
        return false;
    }
    let mut c = card[..INDEX_AT + 0x200].to_vec();
    fix_index(&mut c);
    c[INDEX_AT..INDEX_AT + 0x200] == card[INDEX_AT..INDEX_AT + 0x200]
}

/// Moves shelf entry `id` back into the card: into a free file, else the
/// file used longest ago (which moves to the shelf first). Returns the
/// file it is now in; the card's bytes are changed in place (the caller
/// marks the card written). The details and picture follow it; the shelf
/// entry is removed.
pub fn bring_back(root: &Path, card: &mut [u8], id: &str) -> io::Result<u8> {
    if !card_ok(card) {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "the card file is damaged"));
    }
    let dir = shelf_dir(root).join(id);
    let bytes = fs::read(dir.join("save.bin"))?;
    if bytes.len() != DATA_LEN + ENTRY {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "shelved save is damaged"));
    }
    let f = match free_file(card) {
        Some(f) => f,
        None => {
            let f = oldest(root, card).ok_or_else(|| io::Error::other("no file to swap"))?;
            put(root, card, f)?;
            f
        }
    };
    let at = DATA_AT + usize::from(f) * DATA_LEN;
    let e = INDEX_AT + usize::from(f) * ENTRY;
    card[at..at + DATA_LEN].copy_from_slice(&bytes[..DATA_LEN]);
    card[e..e + ENTRY].copy_from_slice(&bytes[DATA_LEN..]);
    fix_index(card);
    // Its details and picture, as file f's.
    let _ = fs::create_dir_all(pcsave::info_dir(root));
    match fs::read_to_string(dir.join("info.ini")) {
        Ok(t) => {
            let mut info = SaveInfo::parse_ini(f, &t);
            info.file = f;
            pcsave::write_info(root, &info)?;
        }
        Err(_) => {
            let _ = fs::remove_file(pcsave::info_path(root, f, "ini"));
        }
    }
    match fs::read(dir.join("picture.png")) {
        Ok(p) => fs::write(pcsave::info_path(root, f, "png"), p)?,
        Err(_) => {
            let _ = fs::remove_file(pcsave::info_path(root, f, "png"));
        }
    }
    fs::remove_dir_all(&dir)?;
    Ok(f)
}

/// [`bring_back`] on the running machine's card 1 (marked written, so the
/// save folder keeps it). For Load Game, before the game's load starts:
/// the load reads the card's index afresh.
pub fn bring_back_into(m: &mut crate::Machine, root: &Path, id: &str) -> io::Result<u8> {
    let node = m
        .plat
        .mc
        .cards[0]
        .as_mut()
        .and_then(|c| c.nodes.get_mut(CARD_NODE))
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no save file on the card"))?;
    let f = bring_back(root, &mut node.data, id)?;
    m.plat.mc.mark_dirty(0);
    m.log.push(format!("[saves] shelved save {id} moved back into file {}\n", f + 1));
    Ok(f)
}

/// The play time (game frames) in an index entry.
pub fn entry_play_frames(e: &[u8]) -> u32 {
    u32::from_le_bytes([e[8], e[9], e[10], e[11]])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("sor-shelf-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    /// A card file with files `used` taken, file f's data filled with f+1.
    fn card(used: &[u8]) -> Vec<u8> {
        let mut c = vec![0u8; 52_516];
        for &f in used {
            let at = DATA_AT + usize::from(f) * DATA_LEN;
            c[at..at + DATA_LEN].fill(f + 1);
            let e = INDEX_AT + usize::from(f) * ENTRY;
            c[e] = 1;
            c[e + 1] = f % 4;
            c[e + 8] = f;
        }
        fix_index(&mut c);
        c
    }

    fn info(root: &Path, f: u8, time: u64) {
        pcsave::write_info(root, &SaveInfo { file: f, time, level: "Normal".into(), place: format!("P{f}"), play_frames: 60 }).unwrap();
        fs::write(pcsave::info_path(root, f, "png"), [f]).unwrap();
    }

    #[test]
    fn full_card_shelves_oldest_and_brings_back() {
        let root = tmp("full");
        let mut c = card(&(0..10).collect::<Vec<_>>());
        for f in 0..10 {
            info(&root, f, 1000 + u64::from((f + 7) % 10));
        }
        // File 3 is oldest (time 1000).
        assert_eq!(oldest(&root, &c), Some(3));
        let id = put(&root, &c, 3).unwrap();
        let l = list(&root);
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].id, id);
        assert_eq!(l[0].entry[8], 3);
        assert_eq!(l[0].info.as_ref().unwrap().place, "P3");
        // The new save then overwrites file 3 (here: by hand).
        let at = DATA_AT + 3 * DATA_LEN;
        c[at..at + DATA_LEN].fill(0xee);
        c[INDEX_AT + 3 * ENTRY + 8] = 99;
        fix_index(&mut c);
        info(&root, 3, 5000);
        // Bring the old one back: file 4 (time 1001) is now oldest.
        let f = bring_back(&root, &mut c, &id).unwrap();
        assert_eq!(f, 4);
        assert!(index_ok(&c));
        assert!(c[DATA_AT + 4 * DATA_LEN..DATA_AT + 5 * DATA_LEN].iter().all(|&b| b == 4));
        assert_eq!(c[INDEX_AT + 4 * ENTRY + 8], 3);
        assert_eq!(pcsave::read_info(&root, 4).unwrap().place, "P3");
        assert_eq!(fs::read(pcsave::info_path(&root, 4, "png")).unwrap(), [3]);
        // Old file 4 is on the shelf now; the brought-back entry is gone.
        let l = list(&root);
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].entry[8], 4);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn free_file_used_first() {
        let root = tmp("free");
        let mut c = card(&[0, 1, 2]);
        info(&root, 1, 10);
        let id = put(&root, &c, 1).unwrap();
        let f = bring_back(&root, &mut c, &id).unwrap();
        assert_eq!(f, 3);
        assert!(index_ok(&c));
        assert!(list(&root).is_empty());
        let _ = fs::remove_dir_all(&root);
    }
}
