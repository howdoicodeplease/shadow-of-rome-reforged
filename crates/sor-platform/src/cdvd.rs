//! The DVD drive: `libcdvd` (`sceCd*`) and the `cdrom0:` host-I/O device
//! (`sceOpen`/`sceRead`/`sceLseek`/`sceClose`).
//!
//! The disc is the player's own image, reached through the [`Disc`] trait;
//! nothing from it is ever bundled. Reads complete when they are issued: the
//! port has no drive timing, so `sceCdSync` always finds the drive idle. The
//! original game streams with `sceCdRead` + `sceCdSync(1)` polling, which
//! sees "finished" on its first poll; this changes *when* data arrives (a
//! frame earlier at most), never *what* arrives.

use std::collections::BTreeMap;

use crate::mem::{read_cstr, GuestMem};
use crate::snapshot::{Reader, SnapError, Snapshot, Writer};

pub const SECTOR: usize = 2048;

/// `sceCdGetDiskType` for a PS2 DVD.
pub const DISK_TYPE_PS2DVD: i32 = 0x14;
/// `sceCdDiskReady` result: drive ready.
pub const CD_COMPLETE: i32 = 2;

/// The last `sceCdRead` requests (`lsn`, sectors, guest buffer), newest
/// last. Host only, never in snapshots: the real-time music player
/// (`sor_audio::rtmusic`) finds where a stream's file starts from them.
static RECENT_READS: std::sync::Mutex<std::collections::VecDeque<(u32, u32, u32)>> =
    std::sync::Mutex::new(std::collections::VecDeque::new());

fn note_read(lsn: u32, sectors: u32, buf: u32) {
    crate::hle_stats::cd_read(sectors);
    if let Ok(mut q) = RECENT_READS.lock() {
        if q.len() >= 32 {
            q.pop_front();
        }
        q.push_back((lsn, sectors, buf));
    }
}

/// The recent `sceCdRead` requests, oldest first (see `RECENT_READS`).
pub fn recent_reads() -> Vec<(u32, u32, u32)> {
    RECENT_READS.lock().map(|q| q.iter().copied().collect()).unwrap_or_default()
}

/// A read-only 2048-byte-sector disc image.
pub trait Disc {
    /// Number of sectors on the disc.
    fn sectors(&self) -> u32;
    /// Reads one sector; false when `lsn` is past the end or unreadable.
    fn read_sector(&mut self, lsn: u32, out: &mut [u8; SECTOR]) -> bool;
}

/// A disc held in memory (tests, small images).
#[derive(Debug, Clone, Default)]
pub struct MemDisc(pub Vec<u8>);

impl Disc for MemDisc {
    fn sectors(&self) -> u32 {
        (self.0.len() / SECTOR) as u32
    }
    fn read_sector(&mut self, lsn: u32, out: &mut [u8; SECTOR]) -> bool {
        let start = lsn as usize * SECTOR;
        match self.0.get(start..start + SECTOR) {
            Some(s) => {
                out.copy_from_slice(s);
                true
            }
            None => false,
        }
    }
}

/// An ISO 9660 directory record, as far as the game needs it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirRecord {
    pub lsn: u32,
    pub size: u32,
    /// Name as recorded (files keep their `;1`).
    pub name: Vec<u8>,
    pub is_dir: bool,
    /// Recording date: years since 1900, month, day, hour, minute, second.
    pub date: [u8; 6],
}

fn parse_dir(sector_data: &[u8]) -> Vec<DirRecord> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < sector_data.len() {
        let len = sector_data[i] as usize;
        if len == 0 {
            // Records do not cross sectors: skip to the next one.
            i = (i / SECTOR + 1) * SECTOR;
            continue;
        }
        let Some(r) = sector_data.get(i..i + len) else {
            break;
        };
        if len >= 34 {
            let name_len = r[32] as usize;
            let name = r.get(33..33 + name_len).unwrap_or(&[]).to_vec();
            out.push(DirRecord {
                lsn: u32::from_le_bytes([r[2], r[3], r[4], r[5]]),
                size: u32::from_le_bytes([r[10], r[11], r[12], r[13]]),
                name,
                is_dir: r[25] & 2 != 0,
                date: [r[18], r[19], r[20], r[21], r[22], r[23]],
            });
        }
        i += len;
    }
    out
}

fn read_extent(disc: &mut dyn Disc, lsn: u32, size: u32) -> Option<Vec<u8>> {
    let n = (size as usize).div_ceil(SECTOR).max(1);
    let mut out = vec![0; n * SECTOR];
    let mut buf = [0; SECTOR];
    for k in 0..n {
        if !disc.read_sector(lsn + k as u32, &mut buf) {
            return None;
        }
        out[k * SECTOR..(k + 1) * SECTOR].copy_from_slice(&buf);
    }
    Some(out)
}

/// Finds a path such as `\DATA\FILE.BIN;1` (either slash, case-insensitive,
/// `;1` optional) in the image's ISO 9660 tree.
pub fn find(disc: &mut dyn Disc, path: &[u8]) -> Option<DirRecord> {
    let mut pvd = [0; SECTOR];
    if !disc.read_sector(16, &mut pvd) || &pvd[1..6] != b"CD001" {
        return None;
    }
    let root = &pvd[156..156 + 34];
    let mut dir_lsn = u32::from_le_bytes([root[2], root[3], root[4], root[5]]);
    let mut dir_size = u32::from_le_bytes([root[10], root[11], root[12], root[13]]);
    let parts: Vec<&[u8]> = path
        .split(|&c| c == b'\\' || c == b'/')
        .filter(|p| !p.is_empty())
        .collect();
    let mut found = None;
    for (k, part) in parts.iter().enumerate() {
        let last = k + 1 == parts.len();
        let data = read_extent(disc, dir_lsn, dir_size)?;
        let want = strip_version(part);
        let rec = parse_dir(&data)
            .into_iter()
            .find(|r| r.name.len() > 1 && strip_version(&r.name).eq_ignore_ascii_case(want))?;
        if !last {
            if !rec.is_dir {
                return None;
            }
            dir_lsn = rec.lsn;
            dir_size = rec.size;
        }
        found = Some(rec);
    }
    found
}

fn strip_version(name: &[u8]) -> &[u8] {
    match name.iter().position(|&c| c == b';') {
        Some(p) => &name[..p],
        None => name,
    }
}

/// One `sceOpen` handle on `cdrom0:`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OpenFile {
    pub lsn: u32,
    pub size: u32,
    pub pos: u32,
}

/// Drive and file-handle state.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Cdvd {
    pub files: BTreeMap<i32, OpenFile>,
    next_fd: i32,
    /// `sceCdGetError` after the last command.
    pub error: i32,
    /// `sceCdMmode` media mode.
    pub media_mode: i32,
    /// Sector reads served (for statistics and tests).
    pub sectors_read: u64,
}

/// `sceCdGetError` codes.
pub const CDERR_NONE: i32 = 0;
pub const CDERR_READ: i32 = 0x30;
/// Host I/O errors.
pub const EIO_NOENT: i32 = -2;
pub const EIO_BADF: i32 = -9;

impl Cdvd {
    pub fn new() -> Self {
        Self {
            next_fd: 1,
            ..Self::default()
        }
    }

    /// `sceCdSearchFile(fp, name)`: 1 and fills the `sceCdlFILE` (lsn +0,
    /// size +4, name +8 (16 bytes), date +0x18 (8 bytes)) when found, else 0.
    pub fn search_file(
        &mut self,
        disc: Option<&mut dyn Disc>,
        m: &mut dyn GuestMem,
        fp: u32,
        name: u32,
    ) -> i32 {
        let path = read_cstr(m, name);
        let Some(rec) = disc.and_then(|d| find(d, &path)) else {
            return 0;
        };
        m.write_u32(fp, rec.lsn);
        m.write_u32(fp.wrapping_add(4), rec.size);
        let mut n = [0u8; 16];
        let len = rec.name.len().min(15);
        n[..len].copy_from_slice(&rec.name[..len]);
        m.write_bytes(fp.wrapping_add(8), &n);
        // libcdvd's date layout: [0] unused, sec, min, hour, day, month,
        // year (u16 LE, full year). From the ISO record (years since 1900).
        let year = 1900u16 + u16::from(rec.date[0]);
        let date = [
            0,
            rec.date[5],
            rec.date[4],
            rec.date[3],
            rec.date[2],
            rec.date[1],
            year as u8,
            (year >> 8) as u8,
        ];
        m.write_bytes(fp.wrapping_add(0x18), &date);
        1
    }

    /// `sceCdRead(lsn, sectors, buf, mode)`: 1 when the command was taken.
    pub fn read(
        &mut self,
        disc: Option<&mut dyn Disc>,
        m: &mut dyn GuestMem,
        lsn: u32,
        sectors: u32,
        buf: u32,
    ) -> i32 {
        let Some(disc) = disc else {
            self.error = CDERR_READ;
            return 0;
        };
        note_read(lsn, sectors, buf);
        let mut sec = [0; SECTOR];
        for k in 0..sectors {
            if !disc.read_sector(lsn.wrapping_add(k), &mut sec) {
                self.error = CDERR_READ;
                return 1;
            }
            m.write_bytes(buf.wrapping_add(k * SECTOR as u32), &sec);
            self.sectors_read += 1;
        }
        self.error = CDERR_NONE;
        1
    }

    /// `sceOpen("cdrom0:\\PATH;1", flags)`.
    pub fn open(&mut self, disc: Option<&mut dyn Disc>, m: &mut dyn GuestMem, name: u32) -> i32 {
        let full = read_cstr(m, name);
        let path = match full.iter().position(|&c| c == b':') {
            Some(p) => &full[p + 1..],
            None => &full[..],
        };
        let Some(rec) = disc.and_then(|d| find(d, path)) else {
            return EIO_NOENT;
        };
        let fd = self.next_fd;
        self.next_fd += 1;
        self.files.insert(
            fd,
            OpenFile {
                lsn: rec.lsn,
                size: rec.size,
                pos: 0,
            },
        );
        fd
    }

    /// `sceRead(fd, buf, n)`: bytes read.
    pub fn read_file(
        &mut self,
        disc: Option<&mut dyn Disc>,
        m: &mut dyn GuestMem,
        fd: i32,
        buf: u32,
        n: i32,
    ) -> i32 {
        let Some(f) = self.files.get(&fd).copied() else {
            return EIO_BADF;
        };
        let Some(disc) = disc else {
            return EIO_BADF;
        };
        let n = (n.max(0) as u32).min(f.size.saturating_sub(f.pos));
        let mut sec = [0; SECTOR];
        let mut done = 0u32;
        while done < n {
            let at = f.pos + done;
            if !disc.read_sector(f.lsn + at / SECTOR as u32, &mut sec) {
                break;
            }
            let off = (at % SECTOR as u32) as usize;
            let take = (SECTOR - off).min((n - done) as usize);
            m.write_bytes(buf.wrapping_add(done), &sec[off..off + take]);
            done += take as u32;
        }
        if let Some(f) = self.files.get_mut(&fd) {
            f.pos += done;
        }
        done as i32
    }

    /// `sceLseek(fd, offset, whence)`: the new position.
    pub fn lseek(&mut self, fd: i32, offset: i32, whence: i32) -> i32 {
        let Some(f) = self.files.get_mut(&fd) else {
            return EIO_BADF;
        };
        let base = match whence {
            0 => 0i64,
            1 => i64::from(f.pos),
            2 => i64::from(f.size),
            _ => return -22,
        };
        let new = base + i64::from(offset);
        if new < 0 {
            return -22;
        }
        f.pos = new.min(i64::from(u32::MAX)) as u32;
        f.pos as i32
    }

    /// `sceClose(fd)`.
    pub fn close(&mut self, fd: i32) -> i32 {
        if self.files.remove(&fd).is_some() {
            0
        } else {
            EIO_BADF
        }
    }
}

const TAG: u32 = u32::from_le_bytes(*b"CDV1");

impl Snapshot for Cdvd {
    fn save(&self, w: &mut Writer) {
        w.section(TAG);
        w.len(self.files.len());
        for (&fd, f) in &self.files {
            w.i32(fd);
            w.u32(f.lsn);
            w.u32(f.size);
            w.u32(f.pos);
        }
        w.i32(self.next_fd);
        w.i32(self.error);
        w.i32(self.media_mode);
        w.u64(self.sectors_read);
    }

    fn load(r: &mut Reader<'_>) -> Result<Self, SnapError> {
        r.section(TAG)?;
        let mut files = BTreeMap::new();
        for _ in 0..r.len(1024)? {
            let fd = r.i32()?;
            files.insert(
                fd,
                OpenFile {
                    lsn: r.u32()?,
                    size: r.u32()?,
                    pos: r.u32()?,
                },
            );
        }
        Ok(Cdvd {
            files,
            next_fd: r.i32()?,
            error: r.i32()?,
            media_mode: r.i32()?,
            sectors_read: r.u64()?,
        })
    }
}

/// Builds a tiny ISO 9660 image (root with one subdirectory and files), for
/// tests here and in the runtime.
pub fn build_test_iso(files: &[(&str, &[u8])]) -> MemDisc {
    // Layout: 16 system sectors, PVD at 16, terminator 17, root dir at 18,
    // DATA dir at 19, file data from 20.
    fn record(lsn: u32, size: u32, name: &[u8], dir: bool) -> Vec<u8> {
        let len = 33 + name.len() + (name.len() + 1) % 2;
        let mut r = vec![0u8; len];
        r[0] = len as u8;
        r[2..6].copy_from_slice(&lsn.to_le_bytes());
        r[6..10].copy_from_slice(&lsn.to_be_bytes());
        r[10..14].copy_from_slice(&size.to_le_bytes());
        r[14..18].copy_from_slice(&size.to_be_bytes());
        r[18..24].copy_from_slice(&[105, 3, 24, 12, 30, 45]); // 2005-03-24 12:30:45
        r[25] = if dir { 2 } else { 0 };
        r[32] = name.len() as u8;
        r[33..33 + name.len()].copy_from_slice(name);
        r
    }
    let mut data_lsn = 20u32;
    let mut root_files = Vec::new();
    let mut sub_files = Vec::new();
    let mut blobs = Vec::new();
    for (path, content) in files {
        let sectors = content.len().div_ceil(SECTOR).max(1) as u32;
        let (dir, name) = match path.rsplit_once('\\') {
            Some((d, n)) => (d.trim_start_matches('\\'), n),
            None => ("", *path),
        };
        let rec = record(
            data_lsn,
            content.len() as u32,
            format!("{name};1").as_bytes(),
            false,
        );
        if dir.is_empty() {
            root_files.push(rec);
        } else {
            sub_files.push(rec);
        }
        blobs.push((data_lsn, content.to_vec()));
        data_lsn += sectors;
    }
    let mut img = vec![0u8; data_lsn as usize * SECTOR];
    // Root directory: ".", "..", DATA, root files.
    let mut root = record(18, SECTOR as u32, &[0], true);
    root.extend(record(18, SECTOR as u32, &[1], true));
    root.extend(record(19, SECTOR as u32, b"DATA", true));
    for r in &root_files {
        root.extend_from_slice(r);
    }
    img[18 * SECTOR..18 * SECTOR + root.len()].copy_from_slice(&root);
    let mut sub = record(19, SECTOR as u32, &[0], true);
    sub.extend(record(18, SECTOR as u32, &[1], true));
    for r in &sub_files {
        sub.extend_from_slice(r);
    }
    img[19 * SECTOR..19 * SECTOR + sub.len()].copy_from_slice(&sub);
    let pvd = 16 * SECTOR;
    img[pvd] = 1;
    img[pvd + 1..pvd + 6].copy_from_slice(b"CD001");
    img[pvd + 6] = 1;
    let root_rec = record(18, SECTOR as u32, &[0], true);
    img[pvd + 156..pvd + 156 + 34].copy_from_slice(&root_rec[..34]);
    img[17 * SECTOR] = 255;
    img[17 * SECTOR + 1..17 * SECTOR + 6].copy_from_slice(b"CD001");
    for (lsn, blob) in blobs {
        let s = lsn as usize * SECTOR;
        img[s..s + blob.len()].copy_from_slice(&blob);
    }
    MemDisc(img)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mem::{write_cstr, PagedMem};

    fn disc() -> MemDisc {
        let big: Vec<u8> = (0..5000u32).map(|i| (i * 7) as u8).collect();
        build_test_iso(&[("SLES_529.50", b"elf"), ("\\DATA\\BIG.BIN", &big)])
    }

    #[test]
    fn search_file_fills_cdlfile() {
        let mut d = disc();
        let mut m = PagedMem::new();
        write_cstr(&mut m, 0x100, b"\\DATA\\big.bin;1");
        let mut cd = Cdvd::new();
        assert_eq!(cd.search_file(Some(&mut d), &mut m, 0x1000, 0x100), 1);
        assert_eq!(m.read_u32(0x1004), 5000);
        let lsn = m.read_u32(0x1000);
        assert_eq!(lsn, 21);
        assert_eq!(&read_cstr(&mut m, 0x1008), b"BIG.BIN;1");
        assert_eq!(m.read_u16(0x101e), 2005);
        write_cstr(&mut m, 0x100, b"\\NOPE.BIN;1");
        assert_eq!(cd.search_file(Some(&mut d), &mut m, 0x1000, 0x100), 0);
        assert_eq!(cd.search_file(None, &mut m, 0x1000, 0x100), 0);
    }

    #[test]
    fn read_sectors_into_memory() {
        let mut d = disc();
        let mut m = PagedMem::new();
        let mut cd = Cdvd::new();
        assert_eq!(cd.read(Some(&mut d), &mut m, 21, 3, 0x10_0000), 1);
        assert_eq!(m.read_u8(0x10_0000 + 4999), (4999u32 * 7) as u8);
        assert_eq!(cd.error, CDERR_NONE);
        assert_eq!(cd.read(Some(&mut d), &mut m, 10_000, 1, 0x10_0000), 1);
        assert_eq!(cd.error, CDERR_READ);
    }

    #[test]
    fn host_io_open_read_seek_close() {
        let mut d = disc();
        let mut m = PagedMem::new();
        write_cstr(&mut m, 0x100, b"cdrom0:\\DATA\\BIG.BIN;1");
        let mut cd = Cdvd::new();
        let fd = cd.open(Some(&mut d), &mut m, 0x100);
        assert!(fd > 0);
        assert_eq!(cd.lseek(fd, 0, 2), 5000);
        assert_eq!(cd.lseek(fd, 2040, 0), 2040);
        assert_eq!(cd.read_file(Some(&mut d), &mut m, fd, 0x2000, 20), 20);
        for i in 0..20u32 {
            assert_eq!(m.read_u8(0x2000 + i), ((2040 + i) * 7) as u8);
        }
        assert_eq!(cd.lseek(fd, -10, 2), 4990);
        assert_eq!(cd.read_file(Some(&mut d), &mut m, fd, 0x2000, 100), 10);
        assert_eq!(cd.close(fd), 0);
        assert_eq!(cd.close(fd), EIO_BADF);
        write_cstr(&mut m, 0x100, b"cdrom0:\\MISSING;1");
        assert_eq!(cd.open(Some(&mut d), &mut m, 0x100), EIO_NOENT);
    }

    #[test]
    fn snapshot_round_trip() {
        let mut d = disc();
        let mut m = PagedMem::new();
        write_cstr(&mut m, 0x100, b"cdrom0:\\SLES_529.50;1");
        let mut cd = Cdvd::new();
        let fd = cd.open(Some(&mut d), &mut m, 0x100);
        cd.lseek(fd, 1, 0);
        assert_eq!(Cdvd::from_bytes(&cd.to_bytes()).unwrap(), cd);
    }
}
