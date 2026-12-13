//! Memory card 1 kept as ordinary files in a save folder on the PC, with
//! backups and an integrity check.
//!
//! The platform emulates the card as a small in-memory file system
//! ([`sor_platform::mc::Card`]). Here its directories and files mirror a
//! folder one to one:
//!
//! ```text
//! <save folder>/
//!   card1/BESLES-52950SOR/BESLES-52950SOR   the game's own save file (all slots)
//!   card1/BESLES-52950SOR/icon.sys, *.ico   the PS2 browser icon
//!   card1.manifest                          size and CRC-32 of every card file
//!   backups/2026-12-12_18-04-31/...         earlier copies of card1, newest kept
//! ```
//!
//! The card is read from the folder when the game boots and written back
//! whenever the game changes it. Every file goes through a temporary file
//! and a rename, so a crash never leaves half a save. Before the first write
//! of each save the previous card is copied to `backups/`; if a card file no
//! longer matches the manifest (damaged outside the game) the newest backup
//! that does match is used instead, and the damaged copy is kept aside.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use sor_platform::mc::{Card, Node};

/// Folder of the card inside the save folder.
pub const CARD_DIR: &str = "card1";
/// Manifest beside the card folder.
pub const MANIFEST: &str = "card1.manifest";
/// Folder of the backups inside the save folder.
pub const BACKUPS: &str = "backups";
/// First line of a manifest; bumped if its layout ever changes.
const MANIFEST_HEADER: &str = "reforged-card 1";
/// Backups kept when the settings do not say.
pub const DEFAULT_BACKUPS: usize = 10;
/// Writes closer together than this belong to one save (one backup).
const SAVE_GAP: Duration = Duration::from_secs(20);

/// A save folder: the card, its manifest and its backups.
#[derive(Debug, Clone)]
pub struct SaveStore {
    pub root: PathBuf,
    /// Backups kept (0 turns them off).
    pub keep: usize,
    last_write: Option<Instant>,
    /// Messages for the log (what was restored, moved or backed up).
    pub notes: Vec<String>,
}

impl SaveStore {
    pub fn new(root: impl Into<PathBuf>, keep: usize) -> Self {
        SaveStore { root: root.into(), keep, last_write: None, notes: Vec::new() }
    }

    pub fn card_dir(&self) -> PathBuf {
        self.root.join(CARD_DIR)
    }

    fn manifest_path(&self) -> PathBuf {
        self.root.join(MANIFEST)
    }

    pub fn backups_dir(&self) -> PathBuf {
        self.root.join(BACKUPS)
    }

    /// Reads the card (the folder is created if missing; an empty folder is
    /// a freshly formatted card). An older layout with the save directories
    /// straight in the save folder is moved into `card1/` first.
    pub fn load(&mut self) -> io::Result<Card> {
        fs::create_dir_all(self.card_dir())?;
        self.adopt_old_layout()?;
        let card = read_card(&self.card_dir())?;
        let Some(manifest) = read_manifest(&self.manifest_path()) else {
            return Ok(card);
        };
        let bad = mismatches(&card, &manifest);
        if bad.is_empty() {
            return Ok(card);
        }
        self.notes.push(format!(
            "[saves] {} does not match its manifest ({}); looking for a good backup",
            self.card_dir().display(),
            bad.join(", ")
        ));
        for b in self.list_backups()? {
            let Ok(bc) = read_card(&b.join(CARD_DIR)) else { continue };
            let ok = read_manifest(&b.join(MANIFEST)).is_some_and(|m| mismatches(&bc, &m).is_empty());
            if ok {
                let aside = self.root.join(format!("card1-damaged-{}", stamp(SystemTime::now())));
                fs::rename(self.card_dir(), &aside)?;
                copy_dir(&b.join(CARD_DIR), &self.card_dir())?;
                fs::copy(b.join(MANIFEST), self.manifest_path())?;
                self.notes.push(format!(
                    "[saves] restored the card from backup {} (damaged copy kept in {})",
                    b.display(),
                    aside.display()
                ));
                return read_card(&self.card_dir());
            }
        }
        self.notes.push("[saves] no good backup found; using the card as it is".into());
        Ok(card)
    }

    /// Moves `<root>/<save dir>` folders from the first layout (card files
    /// straight in the save folder) into `card1/`.
    fn adopt_old_layout(&mut self) -> io::Result<()> {
        for e in fs::read_dir(&self.root)? {
            let e = e?;
            let name = e.file_name().to_string_lossy().into_owned();
            if e.file_type()?.is_dir() && is_card_save_dir(&name) {
                let to = self.card_dir().join(&name);
                if !to.exists() {
                    fs::rename(e.path(), &to)?;
                    self.notes.push(format!("[saves] moved {name} into {}", self.card_dir().display()));
                }
            }
        }
        Ok(())
    }

    /// Writes the card back: a backup of the previous card first if this is
    /// the first write of a new save, then each changed file atomically,
    /// then the manifest.
    pub fn store(&mut self, card: &Card) -> io::Result<()> {
        let dir = self.card_dir();
        let changed = card.nodes.iter().filter(|(_, n)| !n.is_dir).any(|(p, n)| {
            host_path(&dir, p).is_none_or(|h| fs::read(h).ok().as_deref() != Some(&n.data[..]))
        });
        let now = Instant::now();
        let new_save = self.last_write.is_none_or(|t| now.duration_since(t) > SAVE_GAP);
        if changed {
            if new_save {
                self.backup()?;
            }
            self.last_write = Some(now);
        }
        write_card(&dir, card)?;
        write_manifest(&self.manifest_path(), card)
    }

    /// Copies the card as it is on disk now into `backups/<time>/`, then
    /// drops the oldest backups past `keep`. An empty card is not backed up.
    pub fn backup(&mut self) -> io::Result<Option<PathBuf>> {
        if self.keep == 0 || !has_files(&self.card_dir()) {
            return Ok(None);
        }
        let base = self.backups_dir();
        fs::create_dir_all(&base)?;
        // Time to the millisecond, so names sort in the order made.
        let mut to = base.join(stamp_ms(SystemTime::now()));
        while to.exists() {
            std::thread::sleep(Duration::from_millis(2));
            to = base.join(stamp_ms(SystemTime::now()));
        }
        let tmp = to.with_extension("partial");
        let _ = fs::remove_dir_all(&tmp);
        copy_dir(&self.card_dir(), &tmp.join(CARD_DIR))?;
        // The manifest describes what is on disk; written from the files so
        // a backup always verifies against itself.
        let on_disk = read_card(&self.card_dir())?;
        write_manifest(&tmp.join(MANIFEST), &on_disk)?;
        fs::rename(&tmp, &to)?;
        self.notes.push(format!("[saves] backup {}", to.display()));
        let all = self.list_backups()?;
        for old in all.iter().skip(self.keep) {
            let _ = fs::remove_dir_all(old);
        }
        Ok(Some(to))
    }

    /// Backups, newest first.
    pub fn list_backups(&self) -> io::Result<Vec<PathBuf>> {
        let base = self.backups_dir();
        if !base.exists() {
            return Ok(Vec::new());
        }
        let mut v: Vec<PathBuf> = fs::read_dir(&base)?
            .filter_map(Result::ok)
            .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
            .map(|e| e.path())
            .filter(|p| p.extension().is_none_or(|x| x != "partial"))
            .collect();
        // Names are times, so they sort in order.
        v.sort();
        v.reverse();
        Ok(v)
    }

    /// Replaces this game's save directories on the card with `saves`
    /// (card path -> node), after a backup. Other saves are left alone.
    pub fn replace_saves(&mut self, saves: &BTreeMap<String, Node>) -> io::Result<()> {
        self.load()?;
        self.backup()?;
        let dir = self.card_dir();
        let mut tops: Vec<String> = saves
            .keys()
            .filter_map(|p| p.split('/').find(|s| !s.is_empty()).map(str::to_owned))
            .collect();
        tops.dedup();
        for t in &tops {
            if let Some(h) = host_path(&dir, &format!("/{t}")) {
                if h.exists() {
                    fs::remove_dir_all(h)?;
                }
            }
        }
        let mut card = Card::formatted();
        card.nodes = saves.clone();
        write_card(&dir, &card)?;
        let all = read_card(&dir)?;
        write_manifest(&self.manifest_path(), &all)
    }
}

/// A save directory of this game (`BESLES-52950SOR`).
pub fn is_card_save_dir(name: &str) -> bool {
    name.starts_with("BESLES-52950")
}

fn has_files(dir: &Path) -> bool {
    fs::read_dir(dir).is_ok_and(|mut it| {
        it.any(|e| {
            e.is_ok_and(|e| {
                let p = e.path();
                if p.is_dir() {
                    has_files(&p)
                } else {
                    true
                }
            })
        })
    })
}

/// Reads a card from a folder that mirrors it.
pub fn read_card(dir: &Path) -> io::Result<Card> {
    fs::create_dir_all(dir)?;
    let mut card = Card::formatted();
    walk(dir, "", &mut card.nodes)?;
    Ok(card)
}

/// The card straight in `dir`, without manifest or backups (tools, tests).
pub fn load(dir: &Path) -> io::Result<Card> {
    read_card(dir)
}

fn walk(dir: &Path, prefix: &str, nodes: &mut BTreeMap<String, Node>) -> io::Result<()> {
    for e in fs::read_dir(dir)? {
        let e = e?;
        let Some(name) = e.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        if name.ends_with(".tmp") {
            continue;
        }
        let path = format!("{prefix}/{name}");
        if e.file_type()?.is_dir() {
            nodes.insert(path.clone(), Node { is_dir: true, data: Vec::new() });
            walk(&e.path(), &path, nodes)?;
        } else {
            nodes.insert(path, Node { is_dir: false, data: fs::read(e.path())? });
        }
    }
    Ok(())
}

/// Where a card path (`/BESLES-52950SOR/icon.sys`) lives under `dir`.
fn host_path(dir: &Path, card_path: &str) -> Option<PathBuf> {
    let mut p = dir.to_path_buf();
    for part in card_path.split('/').filter(|s| !s.is_empty()) {
        // Card names are plain; refuse anything that could leave the folder.
        if part == "." || part == ".." || part.contains(['\\', ':']) {
            return None;
        }
        p.push(part);
    }
    Some(p)
}

/// Writes a card into `dir`: directories first, then each file through a
/// temporary file and a rename. Files whose bytes are already on disk are
/// left alone.
pub fn write_card(dir: &Path, card: &Card) -> io::Result<()> {
    for (path, _) in card.nodes.iter().filter(|(_, n)| n.is_dir) {
        if let Some(p) = host_path(dir, path) {
            fs::create_dir_all(p)?;
        }
    }
    for (path, n) in card.nodes.iter().filter(|(_, n)| !n.is_dir) {
        let Some(p) = host_path(dir, path) else { continue };
        if fs::read(&p).is_ok_and(|old| old == n.data) {
            continue;
        }
        if let Some(parent) = p.parent() {
            fs::create_dir_all(parent)?;
        }
        atomic_write(&p, &n.data)?;
    }
    Ok(())
}

/// The card straight in `dir`, without manifest or backups (tools, tests).
pub fn store(dir: &Path, card: &Card) -> io::Result<()> {
    write_card(dir, card)
}

fn atomic_write(p: &Path, data: &[u8]) -> io::Result<()> {
    let mut name = p.file_name().unwrap_or_default().to_os_string();
    name.push(".tmp");
    let tmp = p.with_file_name(name);
    {
        use std::io::Write;
        let mut f = fs::File::create(&tmp)?;
        f.write_all(data)?;
        f.sync_all()?;
    }
    fs::rename(&tmp, p)
}

fn copy_dir(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for e in fs::read_dir(from)? {
        let e = e?;
        let t = to.join(e.file_name());
        if e.file_type()?.is_dir() {
            copy_dir(&e.path(), &t)?;
        } else {
            fs::copy(e.path(), t)?;
        }
    }
    Ok(())
}

// ---------- manifest ----------

/// Card path -> (size, CRC-32) of each file.
type Manifest = BTreeMap<String, (usize, u32)>;

fn write_manifest(path: &Path, card: &Card) -> io::Result<()> {
    let mut s = String::from(MANIFEST_HEADER);
    s.push('\n');
    for (p, n) in card.nodes.iter().filter(|(_, n)| !n.is_dir) {
        s.push_str(&format!("{:08x} {} {p}\n", crc32(&n.data), n.data.len()));
    }
    if fs::read_to_string(path).is_ok_and(|old| old == s) {
        return Ok(());
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    atomic_write(path, s.as_bytes())
}

fn read_manifest(path: &Path) -> Option<Manifest> {
    let text = fs::read_to_string(path).ok()?;
    let mut lines = text.lines();
    if lines.next()? != MANIFEST_HEADER {
        return None;
    }
    let mut m = Manifest::new();
    for l in lines {
        let mut it = l.splitn(3, ' ');
        let crc = u32::from_str_radix(it.next()?, 16).ok()?;
        let size = it.next()?.parse().ok()?;
        m.insert(it.next()?.to_owned(), (size, crc));
    }
    Some(m)
}

/// Files the manifest lists that are missing or differ on the card.
fn mismatches(card: &Card, m: &Manifest) -> Vec<String> {
    m.iter()
        .filter(|(p, &(size, crc))| {
            card.nodes
                .get(*p)
                .is_none_or(|n| n.data.len() != size || crc32(&n.data) != crc)
        })
        .map(|(p, _)| p.clone())
        .collect()
}

/// CRC-32 (IEEE, as zip and PNG use).
pub fn crc32(data: &[u8]) -> u32 {
    let mut c = !0u32;
    for &b in data {
        c ^= u32::from(b);
        for _ in 0..8 {
            c = if c & 1 != 0 { (c >> 1) ^ 0xedb8_8320 } else { c >> 1 };
        }
    }
    !c
}

/// `2026-12-12_18-04-31` (UTC) for backup folder names.
pub fn stamp(t: SystemTime) -> String {
    let secs = t.duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let (days, rem) = (secs / 86_400, secs % 86_400);
    let (y, m, d) = civil(days as i64);
    format!("{y:04}-{m:02}-{d:02}_{:02}-{:02}-{:02}", rem / 3600, rem / 60 % 60, rem % 60)
}

/// [`stamp`] with milliseconds: `2026-12-12_18-04-31-250`.
pub fn stamp_ms(t: SystemTime) -> String {
    let ms = t.duration_since(SystemTime::UNIX_EPOCH).map(|d| d.subsec_millis()).unwrap_or(0);
    format!("{}-{ms:03}", stamp(t))
}

/// Days since 1970-01-01 to (year, month, day).
fn civil(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("sor-savedir-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        d
    }

    fn card(bytes: &[u8]) -> Card {
        let mut c = Card::formatted();
        c.nodes.insert("/BESLES-52950SOR".into(), Node { is_dir: true, data: vec![] });
        c.nodes.insert(
            "/BESLES-52950SOR/BESLES-52950SOR".into(),
            Node { is_dir: false, data: bytes.to_vec() },
        );
        c
    }

    #[test]
    fn round_trip() {
        let dir = tmp("rt");
        let mut s = SaveStore::new(&dir, 3);
        assert!(s.load().unwrap().nodes.is_empty());
        s.store(&card(&[1, 2, 3])).unwrap();
        let mut s2 = SaveStore::new(&dir, 3);
        assert_eq!(s2.load().unwrap(), card(&[1, 2, 3]));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn backups_before_each_save_and_pruned() {
        let dir = tmp("bk");
        let mut s = SaveStore::new(&dir, 2);
        s.load().unwrap();
        s.store(&card(&[1])).unwrap(); // first save: nothing to back up
        assert_eq!(s.list_backups().unwrap().len(), 0);
        for v in 2..6u8 {
            s.last_write = None; // a later save
            s.store(&card(&[v])).unwrap();
        }
        let b = s.list_backups().unwrap();
        assert_eq!(b.len(), 2);
        // The newest backup holds the card from before the last save.
        assert_eq!(read_card(&b[0].join(CARD_DIR)).unwrap(), card(&[4]));
        // Writes of one save (close together) make no further backup.
        s.store(&card(&[6])).unwrap();
        let b2 = s.list_backups().unwrap();
        assert_eq!(b2, b);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn damaged_card_comes_back_from_backup() {
        let dir = tmp("dmg");
        let mut s = SaveStore::new(&dir, 5);
        s.load().unwrap();
        s.store(&card(&[7, 7])).unwrap();
        s.last_write = None;
        s.store(&card(&[8, 8])).unwrap();
        // Damage outside the game: the save file cut short.
        fs::write(dir.join("card1/BESLES-52950SOR/BESLES-52950SOR"), [8]).unwrap();
        let mut s2 = SaveStore::new(&dir, 5);
        let c = s2.load().unwrap();
        assert_eq!(c, card(&[7, 7]), "notes: {:?}", s2.notes);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn old_layout_moves_into_card1() {
        let dir = tmp("old");
        fs::create_dir_all(dir.join("BESLES-52950SOR")).unwrap();
        fs::write(dir.join("BESLES-52950SOR/BESLES-52950SOR"), [5]).unwrap();
        let mut s = SaveStore::new(&dir, 5);
        assert_eq!(s.load().unwrap(), card(&[5]));
        assert!(dir.join("card1/BESLES-52950SOR/BESLES-52950SOR").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn replace_keeps_a_backup() {
        let dir = tmp("rep");
        let mut s = SaveStore::new(&dir, 5);
        s.load().unwrap();
        s.store(&card(&[1])).unwrap();
        s.replace_saves(&card(&[9]).nodes).unwrap();
        assert_eq!(SaveStore::new(&dir, 5).load().unwrap(), card(&[9]));
        let b = s.list_backups().unwrap();
        assert_eq!(read_card(&b[0].join(CARD_DIR)).unwrap(), card(&[1]));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn refuses_escapes() {
        assert!(host_path(Path::new("x"), "/../etc").is_none());
        assert!(host_path(Path::new("x"), "/a/b").is_some());
    }

    #[test]
    fn crc_and_stamp() {
        assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
        assert_eq!(
            stamp(SystemTime::UNIX_EPOCH + Duration::from_secs(1_797_077_018)),
            "2026-12-12_12-03-38"
        );
    }
}
