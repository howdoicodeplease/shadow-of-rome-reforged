//! Replacing the game's data files by asset ID.
//!
//! All of the game's data is in three archives on the disc: `IMAGE0.IMG`
//! (622 files: stages, characters, menus, text, sound banks), `IMAGE1.IMG`
//! (30 movies) and `IMAGE2.IMG` (40 music and voice streams). The game
//! finds a file through a table in its executable, one entry per file:
//! `CMS_FILE_ENTRY { mSect, mSect_size }` (sector offset in the archive and
//! length in sectors), registered by `Cms_ImageRegist` (0x2815b0) and read
//! by `Cms_GetLoadHandle` (0x2812e0) and `CmsT_ReadFile` (0x27e230).
//!
//! So an asset ID is `IMAGE<bank>/<index>`, and it is stable: it is the
//! original's own file number. A replacement is put on the disc past its
//! end (sectors no real disc has), and its table entry is pointed there.
//! The game then loads it exactly as it loads the original. Nothing else
//! changes: with no replacements the disc and the tables are untouched.

use std::collections::HashMap;
use std::fmt;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use sor_machine::Ram;
use sor_platform::cdvd::{self, Disc, SECTOR};

/// One archive.
#[derive(Debug, Clone, Copy)]
pub struct Bank {
    pub name: &'static str,
    /// Its file table in the executable (`CMS_FILE_ENTRY[count]`).
    pub table: u32,
    pub count: u16,
}

/// The archives of SLES_529.50 v1.00 (tables passed to `Cms_ImageRegist`
/// by `classSNDDRV` init; counts checked against each archive's size).
pub const BANKS: [Bank; 3] = [
    Bank {
        name: "IMAGE0",
        table: 0x0045_b1a0,
        count: 622,
    },
    Bank {
        name: "IMAGE1",
        table: 0x0045_c510,
        count: 30,
    },
    Bank {
        name: "IMAGE2",
        table: 0x0045_c600,
        count: 40,
    },
];

/// A file of the game, by archive and index.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AssetId {
    pub bank: u8,
    pub index: u16,
}

impl fmt::Display for AssetId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "IMAGE{}/{:04}", self.bank, self.index)
    }
}

impl AssetId {
    /// `IMAGE0/123`, `image0/0123`, `IMAGE0\0123_title.bin`: the bank, then
    /// the number the file name starts with.
    pub fn parse(s: &str) -> Option<AssetId> {
        let s = s.replace('\\', "/");
        let mut parts = s.trim_matches('/').split('/');
        let bank = parts.next()?;
        let file = parts.next()?;
        if parts.next().is_some() {
            return None;
        }
        let b = bank.to_ascii_uppercase();
        let bank: u8 = b.strip_prefix("IMAGE")?.parse().ok()?;
        let digits: String = file.chars().take_while(char::is_ascii_digit).collect();
        let index: u16 = digits.parse().ok()?;
        let id = AssetId { bank, index };
        id.valid().then_some(id)
    }

    pub fn valid(&self) -> bool {
        BANKS
            .get(self.bank as usize)
            .is_some_and(|b| self.index < b.count)
    }

    /// Address of this file's `CMS_FILE_ENTRY`.
    pub fn entry_addr(&self) -> u32 {
        BANKS[self.bank as usize].table + u32::from(self.index) * 8
    }
}

/// Where each file is, from the disc and the loaded executable.
#[derive(Debug, Clone, Default)]
pub struct Catalogue {
    /// Per bank: the archive's first sector on the disc, and its entries
    /// (sector offset, sectors).
    pub banks: Vec<(u32, Vec<(i32, u32)>)>,
}

impl Catalogue {
    /// Reads the tables from RAM (after the executable is loaded) and
    /// checks them against the archives on the disc.
    pub fn read(disc: &mut dyn Disc, ram: &mut Ram) -> Result<Catalogue, String> {
        let mut banks = Vec::new();
        for b in BANKS {
            let rec = cdvd::find(disc, format!("\\{}.IMG", b.name).as_bytes())
                .ok_or_else(|| format!("{}.IMG not on the disc", b.name))?;
            let mut entries = Vec::with_capacity(b.count as usize);
            let mut end = 0u64;
            for i in 0..u32::from(b.count) {
                let a = b.table + i * 8;
                let sect = i32::from_le_bytes(ram.read_n::<4>(a));
                let size = u32::from_le_bytes(ram.read_n::<4>(a + 4));
                end = end.max(sect as u64 + u64::from(size));
                entries.push((sect, size));
            }
            let total = u64::from(rec.size).div_ceil(SECTOR as u64);
            if end != total {
                return Err(format!(
                    "{}: file table ends at sector {end}, the archive has {total} \
                     (not SLES_529.50 v1.00?)",
                    b.name
                ));
            }
            banks.push((rec.lsn, entries));
        }
        Ok(Catalogue { banks })
    }

    /// First sector and sector count of a file on the original disc.
    pub fn locate(&self, id: AssetId) -> Option<(u32, u32)> {
        let (base, e) = self.banks.get(id.bank as usize)?;
        let &(s, n) = e.get(id.index as usize)?;
        Some((base.wrapping_add(s as u32), n))
    }

    pub fn ids(&self) -> impl Iterator<Item = AssetId> + '_ {
        self.banks.iter().enumerate().flat_map(|(b, (_, e))| {
            (0..e.len()).map(move |i| AssetId {
                bank: b as u8,
                index: i as u16,
            })
        })
    }
}

/// A replacement file placed past the end of the disc.
#[derive(Debug, Clone)]
pub struct Extent {
    pub id: AssetId,
    pub path: PathBuf,
    pub lsn: u32,
    pub sectors: u32,
    pub bytes: u64,
}

/// The player's disc with replacement files added after its last sector.
pub struct OverlayDisc {
    inner: Box<dyn Disc + Send>,
    /// First added sector.
    base: u32,
    extents: Vec<Extent>,
    open: HashMap<usize, File>,
    /// Extents the game has read (each is logged once).
    read: Vec<bool>,
}

/// Sectors after the last replacement file that read as zeros: the game
/// reads in chunks of up to 0x40000 bytes (128 sectors) and may run past a
/// file's end.
const OVERRUN: u32 = 0x400;

/// First sector used for replacements: past the disc, on a round number.
pub fn overlay_base(disc_sectors: u32) -> u32 {
    disc_sectors.div_ceil(0x1000) * 0x1000
}

impl OverlayDisc {
    /// Lays out `files` (in order) from [`overlay_base`]. Returns the disc
    /// and the table writes that point the game at them.
    pub fn new(
        inner: Box<dyn Disc + Send>,
        files: Vec<(AssetId, PathBuf)>,
        cat: &Catalogue,
    ) -> Result<(OverlayDisc, Vec<(u32, Vec<u8>)>), (Box<dyn Disc + Send>, String)> {
        match Self::layout(inner.sectors(), &files, cat) {
            Ok((extents, writes)) => Ok((
                OverlayDisc {
                    base: overlay_base(inner.sectors()),
                    inner,
                    read: vec![false; extents.len()],
                    extents,
                    open: HashMap::new(),
                },
                writes,
            )),
            Err(e) => Err((inner, e)),
        }
    }

    #[allow(clippy::type_complexity)]
    fn layout(
        disc_sectors: u32,
        files: &[(AssetId, PathBuf)],
        cat: &Catalogue,
    ) -> Result<(Vec<Extent>, Vec<(u32, Vec<u8>)>), String> {
        let base = overlay_base(disc_sectors);
        let mut lsn = base;
        let mut extents = Vec::new();
        let mut writes = Vec::new();
        for (id, path) in files.iter().cloned() {
            let bytes = std::fs::metadata(&path)
                .map_err(|e| format!("{}: {e}", path.display()))?
                .len();
            let sectors =
                u32::try_from(bytes.div_ceil(SECTOR as u64)).map_err(|_| "file too large")?;
            let (img, _) = cat.banks[id.bank as usize];
            let rel = lsn.wrapping_sub(img) as i32;
            let mut e = Vec::with_capacity(8);
            e.extend_from_slice(&rel.to_le_bytes());
            e.extend_from_slice(&sectors.to_le_bytes());
            writes.push((id.entry_addr(), e));
            extents.push(Extent {
                id,
                path,
                lsn,
                sectors,
                bytes,
            });
            // Keep each file on its own 16-sector boundary.
            lsn = lsn
                .checked_add(sectors.div_ceil(16) * 16)
                .ok_or("replacement files too large")?;
        }
        Ok((extents, writes))
    }

    pub fn extents(&self) -> &[Extent] {
        &self.extents
    }

    fn read_extra(&mut self, lsn: u32, out: &mut [u8; SECTOR]) -> bool {
        let Some(i) = self
            .extents
            .iter()
            .position(|e| lsn >= e.lsn && lsn < e.lsn + e.sectors.div_ceil(16) * 16)
        else {
            // The game reads files in whole chunks (up to 128 sectors past a
            // file's end), as on the disc where the next file follows: give
            // zeros there rather than a read error, which it retries forever.
            out.fill(0);
            return lsn < self.sectors();
        };
        let e = &self.extents[i];
        if !self.read[i] {
            self.read[i] = true;
            println!("mods: the game loaded {} from {}", e.id, e.path.display());
        }
        out.fill(0);
        let off = u64::from(lsn - e.lsn) * SECTOR as u64;
        if off >= e.bytes {
            return true; // padding
        }
        let f = match self.open.entry(i) {
            std::collections::hash_map::Entry::Occupied(o) => o.into_mut(),
            std::collections::hash_map::Entry::Vacant(v) => match File::open(&e.path) {
                Ok(f) => v.insert(f),
                Err(err) => {
                    eprintln!("mods: {}: {err}", e.path.display());
                    return false;
                }
            },
        };
        let want = (e.bytes - off).min(SECTOR as u64) as usize;
        f.seek(SeekFrom::Start(off)).is_ok() && f.read_exact(&mut out[..want]).is_ok()
    }
}

impl Disc for OverlayDisc {
    fn sectors(&self) -> u32 {
        // Room for chunked reads past the last file (see `read_extra`).
        self.extents.last().map_or(self.inner.sectors(), |e| {
            e.lsn + e.sectors.div_ceil(16) * 16 + OVERRUN
        })
    }
    fn read_sector(&mut self, lsn: u32, out: &mut [u8; SECTOR]) -> bool {
        if lsn >= self.base && !self.extents.is_empty() {
            return self.read_extra(lsn, out);
        }
        self.inner.read_sector(lsn, out)
    }
}

/// Reads one original file from the disc.
pub fn read_original(disc: &mut dyn Disc, cat: &Catalogue, id: AssetId) -> Option<Vec<u8>> {
    let (lsn, n) = cat.locate(id)?;
    let mut out = vec![0u8; n as usize * SECTOR];
    let mut buf = [0u8; SECTOR];
    for k in 0..n {
        if !disc.read_sector(lsn + k, &mut buf) {
            return None;
        }
        out[k as usize * SECTOR..(k as usize + 1) * SECTOR].copy_from_slice(&buf);
    }
    Some(out)
}

/// Every replacement under a mod's `files/` folder: `files/IMAGE0/0123.bin`
/// (anything after the number is ignored, so `0123_title_menu.bin` works).
pub fn scan_files(dir: &Path) -> Vec<(AssetId, PathBuf)> {
    let mut out = Vec::new();
    for b in BANKS {
        let Ok(rd) = std::fs::read_dir(dir.join(b.name).as_path())
            .or_else(|_| std::fs::read_dir(dir.join(b.name.to_ascii_lowercase())))
        else {
            continue;
        };
        for e in rd.flatten() {
            let p = e.path();
            if !p.is_file() {
                continue;
            }
            let name = e.file_name().to_string_lossy().into_owned();
            if let Some(id) = AssetId::parse(&format!("{}/{}", b.name, name)) {
                out.push((id, p));
            }
        }
    }
    out.sort();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asset_ids() {
        assert_eq!(
            AssetId::parse("image0/0123_title.bin"),
            Some(AssetId {
                bank: 0,
                index: 123
            })
        );
        assert_eq!(
            AssetId::parse("IMAGE2\\39"),
            Some(AssetId { bank: 2, index: 39 })
        );
        assert_eq!(AssetId::parse("IMAGE2/40"), None);
        assert_eq!(AssetId::parse("IMAGE3/1"), None);
        assert_eq!(AssetId { bank: 1, index: 7 }.to_string(), "IMAGE1/0007");
        assert_eq!(AssetId { bank: 0, index: 2 }.entry_addr(), 0x45b1b0);
    }

    /// A disc with one 5-sector file at 100, catalogue for IMAGE0 entry 0.
    #[test]
    fn overlay_serves_replacement() {
        let mut img = vec![0u8; 200 * SECTOR];
        img[100 * SECTOR] = 0xaa;
        let disc = cdvd::MemDisc(img);
        let cat = Catalogue {
            banks: vec![(100, vec![(0, 5)]), (0, vec![]), (0, vec![])],
        };
        let dir = std::env::temp_dir().join(format!("sor-mod-vfs-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("0000.bin");
        let mut data = vec![7u8; SECTOR + 10];
        data[SECTOR] = 9;
        std::fs::write(&f, &data).unwrap();
        let id = AssetId { bank: 0, index: 0 };
        let (mut od, writes) = OverlayDisc::new(Box::new(disc), vec![(id, f)], &cat)
            .map_err(|e| e.1)
            .unwrap();
        let base = overlay_base(200);
        assert_eq!(base, 0x1000);
        assert_eq!(
            writes,
            vec![(
                0x45b1a0,
                [(base - 100).to_le_bytes(), 2u32.to_le_bytes()].concat()
            )]
        );
        let mut s = [0u8; SECTOR];
        assert!(od.read_sector(100, &mut s));
        assert_eq!(s[0], 0xaa);
        assert!(od.read_sector(base + 1, &mut s));
        assert_eq!((s[0], s[9], s[10]), (9, 7, 0));
        assert!(od.read_sector(base + 15, &mut s)); // padding
        // Past the last file: zeros for the game's chunked over-reads.
        assert!(od.read_sector(base + 16, &mut s));
        assert!(s.iter().all(|&b| b == 0));
        assert_eq!(od.sectors(), base + 16 + OVERRUN);
        let _ = std::fs::remove_dir_all(dir);
    }
}
