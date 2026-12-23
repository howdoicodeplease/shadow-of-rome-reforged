//! Installs the game from the player's own disc image.
//!
//! The engine ships with no game data. On first run the player points the
//! launcher at their ISO; [`install`] checks that it is the supported disc
//! (the PAL release, SLES-52950, by the SHA-1 of its executable and of its
//! three archives) and copies everything into the game's `game` folder:
//!
//! ```text
//! game/manifest.txt         where each file sat on the disc
//! game/disc/SLES_529.50     the executable, SYSTEM.CNF, MODULES/*.IRX, DUMMY.BIN
//! game/disc/system.bin      the volume descriptors and directories (nonzero sectors only)
//! game/IMAGE0/0000.bin ...  622 game files (stages, characters, menus, text, sound banks)
//! game/IMAGE1/0000.pss ...  30 movies (MPEG-2 program streams)
//! game/IMAGE2/0000.pss ...  40 music and voice streams
//! ```
//!
//! The asset files use the same names as mods (`IMAGE0/0123.bin` is asset
//! `IMAGE0/0123`). [`ExtractedDisc`] serves the game the very sectors the
//! disc held, from those files, so the ISO is no longer needed. [`verify`]
//! proves that: it rebuilds the whole disc from the folder and compares its
//! SHA-1 with the image the data came from.

#![forbid(unsafe_code)]

mod ahead;

use std::collections::HashMap;
use std::fmt::Write as _;
use std::fs::{self, File};
use std::io::{BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use sha1::{Digest, Sha1};
use sor_platform::cdvd::{Disc, SECTOR};

const SECTOR64: u64 = SECTOR as u64;

/// A file of the supported disc and its SHA-1.
struct Known {
    name: &'static str,
    bytes: u64,
    sha1: &'static str,
}

/// Shadow of Rome (Europe, Australia) (En,Fr,De,Es,It), SLES-52950, v1.00.
pub const SERIAL: &str = "SLES-52950";
const DISC_NAME: &str = "Shadow of Rome (Europe, Australia), SLES-52950";
/// The dump the recomp was built against (4,693,753,856 bytes).
const ISO_SHA1: &str = "fd9e175b604e41d298d2b9996dedc44b31e18c3f";
const EXE: &str = "SLES_529.50";
const KNOWN: [Known; 5] = [
    Known { name: "SYSTEM.CNF", bytes: 56, sha1: "a4460eb7871ca636dc667cb1296d3a36a34f49eb" },
    Known { name: "SLES_529.50", bytes: 45_579_696, sha1: "e56561c4b73fd6e01f63c1157bb7ce457fdb65d0" },
    Known { name: "IMAGE0.IMG", bytes: 1_258_616_832, sha1: "c59f615e9802d7a5ccc9f3c03a383a500c0cafd2" },
    Known { name: "IMAGE1.IMG", bytes: 1_469_313_024, sha1: "2bae40f4c399dd6bc72f1f22af62520cf4458fcc" },
    Known { name: "IMAGE2.IMG", bytes: 1_906_769_920, sha1: "d8427eac3990342e433323185964f7c51d04920d" },
];

/// The archives: name, file table in the executable, entries, extension.
/// Same tables as `sor_mod::vfs::BANKS`.
const BANKS: [(&str, u32, u32, &str); 3] = [
    ("IMAGE0", 0x0045_b1a0, 622, "bin"),
    ("IMAGE1", 0x0045_c510, 30, "pss"),
    ("IMAGE2", 0x0045_c600, 40, "pss"),
];

const MANIFEST: &str = "manifest.txt";
const SYSTEM_BIN: &str = "disc/system.bin";
const FORMAT: &str = "reforged-data 1";

fn hex(d: &[u8]) -> String {
    d.iter().fold(String::new(), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    })
}

/// A file found in the ISO's directory tree.
#[derive(Debug, Clone)]
pub struct IsoFile {
    /// Path without the `;1`, `/` separated, e.g. `MODULES/PADMAN.IRX`.
    pub path: String,
    pub lsn: u32,
    pub bytes: u64,
}

/// What [`check`] found in an image.
#[derive(Debug, Clone)]
pub struct Checked {
    pub sectors: u32,
    pub files: Vec<IsoFile>,
    /// Directory extents (kept as system sectors).
    pub dirs: Vec<(u32, u32)>,
    /// Per archive: first sector, then (sector offset, sectors) per entry.
    pub banks: Vec<(u32, Vec<(u32, u32)>)>,
}

/// Progress: a short phase name, bytes done, bytes in all.
pub type Progress<'a> = &'a mut dyn FnMut(&str, u64, u64);

struct Iso {
    file: File,
    sectors: u32,
}

impl Iso {
    fn open(path: &Path) -> Result<Iso, String> {
        let file = File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let len = file.metadata().map_err(|e| e.to_string())?.len();
        if len < 17 * SECTOR64 {
            return Err(format!("{} is too small to be a DVD image", path.display()));
        }
        Ok(Iso { file, sectors: (len / SECTOR64) as u32 })
    }
    fn read(&mut self, lsn: u32, n: usize) -> Result<Vec<u8>, String> {
        let mut b = vec![0u8; n];
        self.file
            .seek(SeekFrom::Start(u64::from(lsn) * SECTOR64))
            .and_then(|_| self.file.read_exact(&mut b))
            .map_err(|e| format!("reading sector {lsn}: {e}"))?;
        Ok(b)
    }
}

fn le32(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

fn walk(iso: &mut Iso, lsn: u32, size: u32, prefix: &str, c: &mut Checked, depth: u32) -> Result<(), String> {
    if depth > 8 {
        return Err("directory tree too deep".into());
    }
    let n = size.div_ceil(SECTOR as u32);
    c.dirs.push((lsn, n));
    let d = iso.read(lsn, n as usize * SECTOR)?;
    let mut i = 0;
    while i < d.len() {
        let l = d[i] as usize;
        if l == 0 {
            i = (i / SECTOR + 1) * SECTOR;
            continue;
        }
        let r = d.get(i..i + l).ok_or("bad directory record")?;
        if l < 34 {
            return Err("bad directory record".into());
        }
        let (ext, bytes, flags, nl) = (le32(r, 2), le32(r, 10), r[25], r[32] as usize);
        let name = r.get(33..33 + nl).ok_or("bad directory record")?;
        if name != [0] && name != [1] {
            let name = String::from_utf8_lossy(name);
            let name = name.split(';').next().unwrap_or_default();
            let path = format!("{prefix}{name}");
            if name.is_empty() || name.contains(['/', '\\']) || name == "." || name == ".." {
                return Err(format!("odd file name {path:?} on the disc"));
            }
            if flags & 2 != 0 {
                walk(iso, ext, bytes, &format!("{path}/"), c, depth + 1)?;
            } else {
                c.files.push(IsoFile { path, lsn: ext, bytes: u64::from(bytes) });
            }
        }
        i += l;
    }
    Ok(())
}

fn sha1_of(iso: &mut Iso, f: &IsoFile) -> Result<String, String> {
    let mut h = Sha1::new();
    iso.file
        .seek(SeekFrom::Start(u64::from(f.lsn) * SECTOR64))
        .map_err(|e| e.to_string())?;
    let mut left = f.bytes;
    let mut buf = vec![0u8; 1 << 20];
    while left > 0 {
        let n = left.min(buf.len() as u64) as usize;
        iso.file.read_exact(&mut buf[..n]).map_err(|e| format!("{}: {e}", f.path))?;
        h.update(&buf[..n]);
        left -= n as u64;
    }
    Ok(hex(&h.finalize()))
}

/// Reads an ELF's loadable segments and returns the bytes at `vaddr`.
fn elf_read(elf: &[u8], vaddr: u32, n: usize) -> Option<&[u8]> {
    if elf.get(..4)? != b"\x7fELF" {
        return None;
    }
    let phoff = le32(elf, 28) as usize;
    let phnum = u16::from_le_bytes([*elf.get(44)?, *elf.get(45)?]) as usize;
    for i in 0..phnum {
        let p = elf.get(phoff + 32 * i..phoff + 32 * i + 32)?;
        let (kind, off, va, filesz) = (le32(p, 0), le32(p, 4), le32(p, 8), le32(p, 16));
        if kind == 1 && vaddr >= va && u64::from(vaddr) + n as u64 <= u64::from(va) + u64::from(filesz) {
            let at = (off + (vaddr - va)) as usize;
            return elf.get(at..at + n);
        }
    }
    None
}

fn find<'a>(c: &'a Checked, name: &str) -> Option<&'a IsoFile> {
    c.files.iter().find(|f| f.path.eq_ignore_ascii_case(name))
}

/// Checks that `path` is the supported disc and reads its layout. Hashes
/// the executable (45 MB); the archives are hashed while [`install`]
/// copies them.
pub fn check(path: &Path) -> Result<Checked, String> {
    let mut iso = Iso::open(path)?;
    let pvd = iso.read(16, SECTOR)?;
    if &pvd[1..6] != b"CD001" || pvd[0] != 1 {
        return Err(format!(
            "{} is not a DVD image (.iso). If it is a .bin/.cue, .chd, .cso or .7z, \
             convert or unpack it to .iso first.",
            path.display()
        ));
    }
    let mut c = Checked { sectors: iso.sectors, files: Vec::new(), dirs: Vec::new(), banks: Vec::new() };
    let root = &pvd[156..190];
    walk(&mut iso, le32(root, 2), le32(root, 10), "", &mut c, 0)?;

    let not_ours = |what: &str| {
        format!(
            "This disc image is not {DISC_NAME} ({what}). \
             Shadow of Rome: Reforged is built from that disc's executable and \
             runs only from it."
        )
    };
    let cnf = find(&c, "SYSTEM.CNF").ok_or_else(|| not_ours("no SYSTEM.CNF: not a PS2 disc"))?.clone();
    let text = iso.read(cnf.lsn, SECTOR)?;
    let text = String::from_utf8_lossy(&text[..(cnf.bytes as usize).min(SECTOR)]).to_string();
    if !text.contains(EXE) {
        let boot = text.lines().find(|l| l.contains("BOOT2")).unwrap_or("").trim().to_string();
        return Err(not_ours(&format!("it boots {boot}")));
    }
    for k in &KNOWN {
        let f = find(&c, k.name).ok_or_else(|| not_ours(&format!("{} missing", k.name)))?;
        if f.bytes != k.bytes {
            return Err(not_ours(&format!("{} has a different size", k.name)));
        }
        let end = u64::from(f.lsn) + f.bytes.div_ceil(SECTOR64);
        if end > u64::from(c.sectors) {
            return Err(format!(
                "The disc image is cut short ({} ends past the end of the file). \
                 Dump the disc again.",
                k.name
            ));
        }
    }
    let exe = find(&c, EXE).cloned().ok_or_else(|| not_ours("no executable"))?;
    if sha1_of(&mut iso, &exe)? != KNOWN[1].sha1 {
        return Err(not_ours("its executable differs: another version or a modified image"));
    }
    let elf = iso.read(exe.lsn, exe.bytes as usize)?;
    for (name, table, count, _) in BANKS {
        let img = find(&c, &format!("{name}.IMG")).ok_or_else(|| not_ours("archive missing"))?;
        let t = elf_read(&elf, table, count as usize * 8).ok_or("file table not in the executable")?;
        let mut entries = Vec::new();
        let mut at = 0u32;
        for i in 0..count as usize {
            let (s, n) = (le32(t, i * 8), le32(t, i * 8 + 4));
            if s != at {
                return Err(format!("{name}: entry {i} is not where it should be"));
            }
            entries.push((s, n));
            at = s.checked_add(n).ok_or("bad file table")?;
        }
        if u64::from(at) != img.bytes.div_ceil(SECTOR64) {
            return Err(format!("{name}: the file table does not cover the archive"));
        }
        c.banks.push((img.lsn, entries));
    }
    Ok(c)
}

/// One extracted file and where it sat on the disc.
#[derive(Debug, Clone)]
struct Extent {
    lsn: u32,
    sectors: u32,
    bytes: u64,
    path: String,
}

fn plan(c: &Checked) -> Vec<Extent> {
    let mut out = Vec::new();
    for (b, (base, entries)) in c.banks.iter().enumerate() {
        let (name, _, _, ext) = BANKS[b];
        for (i, &(s, n)) in entries.iter().enumerate() {
            out.push(Extent {
                lsn: base + s,
                sectors: n,
                bytes: u64::from(n) * SECTOR64,
                path: format!("{name}/{i:04}.{ext}"),
            });
        }
    }
    for f in &c.files {
        if BANKS.iter().any(|b| f.path.eq_ignore_ascii_case(&format!("{}.IMG", b.0))) {
            continue;
        }
        out.push(Extent {
            lsn: f.lsn,
            sectors: f.bytes.div_ceil(SECTOR64) as u32,
            bytes: f.bytes,
            path: format!("disc/{}", f.path),
        });
    }
    out.sort_by_key(|e| e.lsn);
    out
}

/// Removes a folder left by an install that did not finish.
fn clear(dir: &Path) {
    if dir.exists() {
        let _ = fs::remove_dir_all(dir);
    }
}

/// Extracts `iso` into `dest` (created; must not exist yet). Writes to
/// `dest` + `.partial` and renames at the end, so a cancelled install
/// leaves nothing half-done behind.
pub fn install(iso_path: &Path, dest: &Path, progress: Progress) -> Result<Checked, String> {
    progress("Checking the disc image", 0, 1);
    let c = check(iso_path)?;
    if dest.exists() {
        return Err(format!("{} already exists", dest.display()));
    }
    let tmp = dest.with_extension("partial");
    clear(&tmp);
    let r = extract(iso_path, &c, &tmp, progress);
    if let Err(e) = r {
        clear(&tmp);
        return Err(e);
    }
    fs::rename(&tmp, dest).map_err(|e| format!("{}: {e}", dest.display()))?;
    Ok(c)
}

fn extract(iso_path: &Path, c: &Checked, tmp: &Path, progress: Progress) -> Result<(), String> {
    let io = |p: &Path, e: std::io::Error| {
        let full = e.raw_os_error() == Some(112) || e.raw_os_error() == Some(28);
        if full {
            format!("Not enough free space for the game data (about 4.7 GB) in {}", tmp.display())
        } else {
            format!("{}: {e}", p.display())
        }
    };
    let extents = plan(c);
    let mut iso = Iso::open(iso_path)?;
    for (b, _) in BANKS.iter().enumerate() {
        fs::create_dir_all(tmp.join(BANKS[b].0)).map_err(|e| io(tmp, e))?;
    }
    // Known files, hashed as the copy passes through them.
    let mut checks: Vec<(u32, u64, usize, Sha1)> = KNOWN
        .iter()
        .enumerate()
        .map(|(i, k)| (find(c, k.name).map_or(0, |f| f.lsn), k.bytes, i, Sha1::new()))
        .collect();
    let mut whole = Sha1::new();
    let mut sys = BufWriter::new({
        fs::create_dir_all(tmp.join("disc")).map_err(|e| io(tmp, e))?;
        File::create(tmp.join(SYSTEM_BIN)).map_err(|e| io(tmp, e))?
    });
    let mut sys_runs: Vec<(u32, u32, u32)> = Vec::new(); // lsn, count, offset
    let mut sys_at = 0u32;

    let total = u64::from(c.sectors) * SECTOR64;
    const CHUNK: u32 = 512; // sectors per read (1 MiB)
    let mut buf = vec![0u8; CHUNK as usize * SECTOR];
    let mut next = 0usize; // next extent to open
    let mut cur: Option<(usize, BufWriter<File>, u64)> = None; // extent, writer, written
    iso.file.seek(SeekFrom::Start(0)).map_err(|e| e.to_string())?;
    let mut lsn = 0u32;
    while lsn < c.sectors {
        let n = CHUNK.min(c.sectors - lsn);
        let data = &mut buf[..n as usize * SECTOR];
        iso.file.read_exact(data).map_err(|e| format!("reading the disc image: {e}"))?;
        whole.update(&*data);
        for k in 0..n {
            let s = lsn + k;
            let sec = &data[k as usize * SECTOR..(k as usize + 1) * SECTOR];
            for (start, bytes, _, h) in checks.iter_mut() {
                let off = u64::from(s.wrapping_sub(*start)) * SECTOR64;
                if s >= *start && off < *bytes {
                    let take = (*bytes - off).min(SECTOR64) as usize;
                    h.update(&sec[..take]);
                }
            }
            // Close the current file once past it; open the next at its start.
            if let Some((i, _, _)) = &cur {
                let e = &extents[*i];
                if s >= e.lsn + e.sectors {
                    let (i, mut w, _) = cur.take().expect("open file");
                    w.flush().map_err(|e| io(&tmp.join(&extents[i].path), e))?;
                }
            }
            while cur.is_none() && next < extents.len() && extents[next].lsn <= s {
                let e = &extents[next];
                if s < e.lsn + e.sectors.max(1) && s == e.lsn {
                    let p = tmp.join(&e.path);
                    if let Some(d) = p.parent() {
                        fs::create_dir_all(d).map_err(|err| io(d, err))?;
                    }
                    let f = File::create(&p).map_err(|err| io(&p, err))?;
                    if e.sectors == 0 {
                        drop(f);
                    } else {
                        cur = Some((next, BufWriter::with_capacity(1 << 20, f), 0));
                    }
                } else {
                    // Overlapping or empty extent: write it from a re-read.
                    copy_extent(&mut iso, tmp, e).map_err(|err| io(&tmp.join(&e.path), err))?;
                    iso.file
                        .seek(SeekFrom::Start(u64::from(lsn + n) * SECTOR64))
                        .map_err(|e| e.to_string())?;
                }
                next += 1;
            }
            match &mut cur {
                Some((i, w, written)) => {
                    let e = &extents[*i];
                    let take = (e.bytes - *written).min(SECTOR64) as usize;
                    w.write_all(&sec[..take]).map_err(|err| io(&tmp.join(&e.path), err))?;
                    *written += take as u64;
                }
                None => {
                    if sec.iter().any(|&b| b != 0) {
                        match sys_runs.last_mut() {
                            Some((l, cnt, _)) if *l + *cnt == s => *cnt += 1,
                            _ => sys_runs.push((s, 1, sys_at)),
                        }
                        sys.write_all(sec).map_err(|e| io(&tmp.join(SYSTEM_BIN), e))?;
                        sys_at += 1;
                    }
                }
            }
        }
        lsn += n;
        progress("Copying the game files", u64::from(lsn) * SECTOR64, total);
    }
    if let Some((i, mut w, _)) = cur.take() {
        w.flush().map_err(|e| io(&tmp.join(&extents[i].path), e))?;
    }
    sys.flush().map_err(|e| io(&tmp.join(SYSTEM_BIN), e))?;
    for (_, _, i, h) in checks {
        if hex(&h.finalize()) != KNOWN[i].sha1 {
            return Err(format!(
                "{} on this disc image does not match the retail disc (a bad dump or a \
                 modified image). Dump the disc again.",
                KNOWN[i].name
            ));
        }
    }
    let iso_sha1 = hex(&whole.finalize());

    let mut m = format!(
        "{FORMAT}\n# Game data extracted from your own disc by Shadow of Rome: Reforged.\n\
         # Do not edit: lines map each file back to where it sat on the disc.\n\
         disc {SERIAL}\niso-sha1 {iso_sha1}\nsectors {}\n",
        c.sectors
    );
    for e in &extents {
        let _ = writeln!(m, "file {} {} {}", e.lsn, e.bytes, e.path);
    }
    for (l, n, o) in &sys_runs {
        let _ = writeln!(m, "sys {l} {n} {o}");
    }
    fs::write(tmp.join(MANIFEST), m).map_err(|e| io(tmp, e))?;
    Ok(())
}

fn copy_extent(iso: &mut Iso, tmp: &Path, e: &Extent) -> std::io::Result<()> {
    let p = tmp.join(&e.path);
    if let Some(d) = p.parent() {
        fs::create_dir_all(d)?;
    }
    let mut w = BufWriter::new(File::create(&p)?);
    iso.file.seek(SeekFrom::Start(u64::from(e.lsn) * SECTOR64))?;
    std::io::copy(&mut (&mut iso.file).take(e.bytes), &mut w)?;
    w.flush()
}

/// The parsed manifest of an installed `game` folder.
#[derive(Debug, Clone)]
pub struct Manifest {
    pub iso_sha1: String,
    pub sectors: u32,
    files: Vec<Extent>,
    sys: Vec<(u32, u32, u32)>,
}

impl Manifest {
    pub fn load(dir: &Path) -> Result<Manifest, String> {
        let p = dir.join(MANIFEST);
        let text = fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))?;
        let mut lines = text.lines();
        if lines.next() != Some(FORMAT) {
            return Err(format!("{}: not game data from this version", p.display()));
        }
        let mut m = Manifest { iso_sha1: String::new(), sectors: 0, files: Vec::new(), sys: Vec::new() };
        let bad = |l: &str| format!("{}: bad line {l:?}", p.display());
        for l in lines {
            let mut w = l.splitn(4, ' ');
            match w.next() {
                Some("iso-sha1") => m.iso_sha1 = w.next().unwrap_or_default().to_string(),
                Some("sectors") => m.sectors = w.next().and_then(|v| v.parse().ok()).ok_or_else(|| bad(l))?,
                Some("file") => {
                    let lsn: u32 = w.next().and_then(|v| v.parse().ok()).ok_or_else(|| bad(l))?;
                    let bytes: u64 = w.next().and_then(|v| v.parse().ok()).ok_or_else(|| bad(l))?;
                    let path = w.next().ok_or_else(|| bad(l))?.to_string();
                    if path.contains("..") || path.starts_with(['/', '\\']) || path.contains(':') {
                        return Err(bad(l));
                    }
                    let sectors = bytes.div_ceil(SECTOR64) as u32;
                    m.files.push(Extent { lsn, sectors, bytes, path });
                }
                Some("sys") => {
                    let v: Vec<u32> = w.filter_map(|v| v.parse().ok()).collect();
                    let [a, b, c] = v[..] else { return Err(bad(l)) };
                    m.sys.push((a, b, c));
                }
                _ => {}
            }
        }
        m.files.sort_by_key(|e| e.lsn);
        m.sys.sort_unstable();
        if m.sectors == 0 || m.files.is_empty() {
            return Err(format!("{}: incomplete", p.display()));
        }
        Ok(m)
    }

    /// Asset files (relative paths), for tools.
    pub fn files(&self) -> impl Iterator<Item = &str> {
        self.files.iter().map(|e| e.path.as_str())
    }
}

/// Is there installed game data in `dir`? Quick: reads the manifest and
/// checks every file is there at its size.
pub fn installed(dir: &Path) -> Result<Manifest, String> {
    let m = Manifest::load(dir)?;
    for e in &m.files {
        let p = dir.join(&e.path);
        match fs::metadata(&p) {
            Ok(md) if md.len() == e.bytes => {}
            Ok(_) => return Err(format!("{} has the wrong size: reinstall from your disc", p.display())),
            Err(_) => return Err(format!("{} is missing: reinstall from your disc", p.display())),
        }
    }
    Ok(m)
}

/// The disc, served from an installed `game` folder: the same bytes, sector
/// for sector, as the image it was extracted from.
pub struct ExtractedDisc {
    dir: PathBuf,
    m: Manifest,
    open: HashMap<usize, File>,
    system: Option<File>,
    ahead: Option<&'static ahead::Ahead>,
}

impl ExtractedDisc {
    pub fn open(dir: &Path) -> Result<ExtractedDisc, String> {
        let m = installed(dir)?;
        let system = File::open(dir.join(SYSTEM_BIN)).ok();
        Ok(ExtractedDisc { dir: dir.to_path_buf(), m, open: HashMap::new(), system, ahead: None })
    }

    /// Reads the files into memory in the background, so that the game does
    /// not wait for the disk while playing (see `ahead`).
    pub fn read_ahead(mut self) -> Self {
        let files = self.m.files.iter().map(|f| f.path.clone()).collect();
        self.ahead = ahead::start(self.dir.clone(), files);
        self
    }

    pub fn manifest(&self) -> &Manifest {
        &self.m
    }

    fn file(&mut self, i: usize) -> Option<&mut File> {
        if !self.open.contains_key(&i) {
            if self.open.len() >= 64 {
                self.open.clear();
            }
            let p = self.dir.join(&self.m.files[i].path);
            match File::open(&p) {
                Ok(f) => {
                    self.open.insert(i, f);
                }
                Err(e) => {
                    eprintln!("game data: {}: {e}", p.display());
                    return None;
                }
            }
        }
        self.open.get_mut(&i)
    }
}

impl Disc for ExtractedDisc {
    fn sectors(&self) -> u32 {
        self.m.sectors
    }
    fn read_sector(&mut self, lsn: u32, out: &mut [u8; SECTOR]) -> bool {
        if lsn >= self.m.sectors {
            return false;
        }
        out.fill(0);
        let i = self.m.files.partition_point(|e| e.lsn <= lsn);
        if i > 0 {
            let e = &self.m.files[i - 1];
            if lsn < e.lsn + e.sectors {
                let off = u64::from(lsn - e.lsn) * SECTOR64;
                let want = (e.bytes - off).min(SECTOR64) as usize;
                if let Some(a) = self.ahead {
                    a.game_reads(i - 1);
                }
                // One retry on a fresh handle: network and cloud-synced
                // folders can fail a read now and then.
                for attempt in 0..2 {
                    let Some(f) = self.file(i - 1) else { return false };
                    match f.seek(SeekFrom::Start(off)).and_then(|_| f.read_exact(&mut out[..want])) {
                        Ok(()) => return true,
                        Err(err) => {
                            self.open.remove(&(i - 1));
                            if attempt == 1 {
                                let p = self.dir.join(&self.m.files[i - 1].path);
                                eprintln!("game data: {} (sector {lsn}): {err}", p.display());
                            }
                        }
                    }
                }
                return false;
            }
        }
        let j = self.m.sys.partition_point(|s| s.0 <= lsn);
        if j > 0 {
            let (l, n, o) = self.m.sys[j - 1];
            if lsn < l + n {
                let Some(f) = self.system.as_mut() else { return false };
                let off = u64::from(o + (lsn - l)) * SECTOR64;
                return f.seek(SeekFrom::Start(off)).is_ok() && f.read_exact(out).is_ok();
            }
        }
        true // a sector of zeros on the disc
    }
}

/// Rebuilds the whole disc from the folder and checks its SHA-1 against
/// the image it was extracted from. Slow (reads 4.7 GB).
pub fn verify(dir: &Path, progress: Progress) -> Result<(), String> {
    let mut d = ExtractedDisc::open(dir)?;
    let mut h = Sha1::new();
    let mut s = [0u8; SECTOR];
    let total = u64::from(d.sectors()) * SECTOR64;
    for lsn in 0..d.sectors() {
        if !d.read_sector(lsn, &mut s) {
            return Err(format!("sector {lsn} could not be read from {}", dir.display()));
        }
        h.update(s);
        if lsn % 4096 == 0 {
            progress("Checking the game data", u64::from(lsn) * SECTOR64, total);
        }
    }
    progress("Checking the game data", total, total);
    let got = hex(&h.finalize());
    if got != d.m.iso_sha1 {
        return Err(format!("the game data in {} is damaged: reinstall from your disc", dir.display()));
    }
    Ok(())
}

/// Is `sha1` the exact dump the recomp was made against?
pub fn is_reference_dump(sha1: &str) -> bool {
    sha1 == ISO_SHA1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn elf_reader_rejects_non_elf() {
        assert!(elf_read(b"nope", 0, 4).is_none());
    }

    #[test]
    fn zero_and_system_sectors() {
        let dir = std::env::temp_dir().join(format!("sor-install-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("disc")).unwrap();
        fs::create_dir_all(dir.join("IMAGE0")).unwrap();
        fs::write(dir.join("disc/system.bin"), [7u8; SECTOR]).unwrap();
        fs::write(dir.join("IMAGE0/0000.bin"), vec![5u8; SECTOR * 2]).unwrap();
        fs::write(dir.join("disc/A.TXT"), b"hi").unwrap();
        fs::write(
            dir.join(MANIFEST),
            format!("{FORMAT}\niso-sha1 x\nsectors 20\nfile 10 4096 IMAGE0/0000.bin\nfile 12 2 disc/A.TXT\nsys 16 1 0\n"),
        )
        .unwrap();
        let mut d = ExtractedDisc::open(&dir).unwrap();
        let mut s = [1u8; SECTOR];
        assert!(d.read_sector(0, &mut s) && s.iter().all(|&b| b == 0));
        assert!(d.read_sector(11, &mut s) && s.iter().all(|&b| b == 5));
        assert!(d.read_sector(12, &mut s) && &s[..3] == b"hi\0");
        assert!(d.read_sector(16, &mut s) && s.iter().all(|&b| b == 7));
        assert!(!d.read_sector(20, &mut s));
        let _ = fs::remove_dir_all(&dir);
    }
}
