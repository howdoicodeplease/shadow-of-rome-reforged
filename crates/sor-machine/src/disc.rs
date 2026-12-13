//! The player's disc image on the host, and the boot executable inside it.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use sor_platform::cdvd::{self, Disc, SECTOR};

/// A 2048-byte-sector ISO image read from a file on demand.
pub struct FileDisc {
    file: File,
    sectors: u32,
}

impl FileDisc {
    pub fn open(path: &Path) -> std::io::Result<Self> {
        let file = File::open(path)?;
        let len = file.metadata()?.len();
        Ok(FileDisc {
            file,
            sectors: (len / SECTOR as u64) as u32,
        })
    }
}

impl Disc for FileDisc {
    fn sectors(&self) -> u32 {
        self.sectors
    }
    fn read_sector(&mut self, lsn: u32, out: &mut [u8; SECTOR]) -> bool {
        if lsn >= self.sectors {
            return false;
        }
        self.file
            .seek(SeekFrom::Start(u64::from(lsn) * SECTOR as u64))
            .and_then(|_| self.file.read_exact(out))
            .is_ok()
    }
}

/// Wraps a disc and records every sector range read, in order (for the
/// boot log and for fetching partial images during development).
pub struct LoggedDisc<D: Disc> {
    pub inner: D,
    pub reads: std::sync::Arc<std::sync::Mutex<Vec<(u32, bool)>>>,
}

impl<D: Disc> Disc for LoggedDisc<D> {
    fn sectors(&self) -> u32 {
        self.inner.sectors()
    }
    fn read_sector(&mut self, lsn: u32, out: &mut [u8; SECTOR]) -> bool {
        let ok = self.inner.read_sector(lsn, out);
        if let Ok(mut r) = self.reads.lock() {
            r.push((lsn, ok));
        }
        ok
    }
}

/// A full-size image of which only some sectors are present (a sparse file
/// plus a list of present ranges, `start count` per line). Development aid
/// for machines that hold only the parts of the disc a run needs; a read of
/// a missing sector fails like a bad sector would.
pub struct PartialDisc {
    file: FileDisc,
    present: Vec<(u32, u32)>,
}

impl PartialDisc {
    pub fn open(image: &Path, ranges: &Path) -> std::io::Result<Self> {
        let file = FileDisc::open(image)?;
        let text = std::fs::read_to_string(ranges)?;
        let mut present: Vec<(u32, u32)> = text
            .lines()
            .filter_map(|l| {
                let mut it = l.split_whitespace();
                Some((it.next()?.parse().ok()?, it.next()?.parse().ok()?))
            })
            .collect();
        present.sort_unstable();
        Ok(PartialDisc { file, present })
    }
    fn has(&self, lsn: u32) -> bool {
        self.present
            .iter()
            .any(|&(s, n)| lsn >= s && lsn < s.saturating_add(n))
    }
}

impl Disc for PartialDisc {
    fn sectors(&self) -> u32 {
        self.file.sectors()
    }
    fn read_sector(&mut self, lsn: u32, out: &mut [u8; SECTOR]) -> bool {
        if !self.has(lsn) {
            // A partial image is a development aid: the game retries failed
            // reads inside one frame forever, so stop with the sector to
            // fetch rather than hang.
            eprintln!("MISSING-SECTOR {lsn}");
            std::process::exit(3);
        }
        self.file.read_sector(lsn, out)
    }
}

/// Reads a whole file from the disc by path.
pub fn read_file(disc: &mut dyn Disc, path: &[u8]) -> Option<Vec<u8>> {
    let rec = cdvd::find(disc, path)?;
    let mut out = Vec::with_capacity(rec.size as usize);
    let mut buf = [0u8; SECTOR];
    let mut left = rec.size as usize;
    let mut lsn = rec.lsn;
    while left > 0 {
        if !disc.read_sector(lsn, &mut buf) {
            return None;
        }
        let n = left.min(SECTOR);
        out.extend_from_slice(&buf[..n]);
        left -= n;
        lsn += 1;
    }
    Some(out)
}

/// The boot executable's path from `SYSTEM.CNF` (`BOOT2 = cdrom0:\X;1`).
pub fn boot_path(disc: &mut dyn Disc) -> Option<Vec<u8>> {
    let cnf = read_file(disc, b"\\SYSTEM.CNF")?;
    let text = String::from_utf8_lossy(&cnf);
    let line = text.lines().find(|l| l.trim_start().starts_with("BOOT2"))?;
    let path = line.split('=').nth(1)?.trim();
    let path = path.strip_prefix("cdrom0:").unwrap_or(path);
    Some(path.as_bytes().to_vec())
}
