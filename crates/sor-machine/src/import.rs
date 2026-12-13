//! Reads Shadow of Rome saves from other places: PCSX2 memory card files
//! (`.ps2`, `.mcd`, `.bin`: raw 8 MB cards, with or without ECC), PCSX2
//! folder memory cards, `.psu` exports (uLaunchELF, mymc) and plain folders
//! that hold a `BESLES-52950SOR` save directory.
//!
//! The result is the game's save directories as card nodes (path -> node),
//! ready for [`crate::savedir::SaveStore::replace_saves`].

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use sor_platform::mc::Node;

use crate::savedir::is_card_save_dir;

/// Card path -> node, for this game's save directories only.
pub type Saves = BTreeMap<String, Node>;

/// Reads saves from a card file, a `.psu`, or a folder.
pub fn read_any(path: &Path) -> Result<Saves, String> {
    // A file picked inside a PCSX2 folder card stands for the folder.
    let in_folder_card = path.file_name().is_some_and(|n| n.to_string_lossy().starts_with("_pcsx2"));
    let path = match path.parent() {
        Some(p) if in_folder_card => p,
        _ => path,
    };
    let saves = if path.is_dir() {
        read_folder(path)?
    } else {
        let data = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        if data.starts_with(MAGIC) {
            read_ps2_card(&data)?
        } else if path.extension().is_some_and(|x| x.eq_ignore_ascii_case("psu")) {
            read_psu(&data)?
        } else {
            return Err(format!(
                "{}: not a PS2 memory card image or .psu export",
                path.display()
            ));
        }
    };
    if saves.values().all(|n| n.is_dir) {
        return Err(format!("no Shadow of Rome (BESLES-52950) save found in {}", path.display()));
    }
    Ok(saves)
}

// ---------- folders (PCSX2 folder memory cards, copies of card1) ----------

/// A folder that holds `BESLES-52950SOR/`, or is that directory itself.
/// A save folder of this port (with `card1/` in it) works too.
pub fn read_folder(dir: &Path) -> Result<Saves, String> {
    let io = |e: std::io::Error| format!("{}: {e}", dir.display());
    let name = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let mut out = Saves::new();
    if is_card_save_dir(&name) {
        add_dir(dir, &format!("/{name}"), &mut out).map_err(io)?;
        return Ok(out);
    }
    let base = if dir.join(crate::savedir::CARD_DIR).is_dir() {
        dir.join(crate::savedir::CARD_DIR)
    } else {
        dir.to_path_buf()
    };
    for e in fs::read_dir(&base).map_err(io)? {
        let e = e.map_err(io)?;
        let n = e.file_name().to_string_lossy().into_owned();
        if e.file_type().map_err(io)?.is_dir() && is_card_save_dir(&n) {
            add_dir(&e.path(), &format!("/{n}"), &mut out).map_err(io)?;
        }
    }
    Ok(out)
}

fn add_dir(dir: &Path, card: &str, out: &mut Saves) -> std::io::Result<()> {
    out.insert(card.to_owned(), Node { is_dir: true, data: Vec::new() });
    for e in fs::read_dir(dir)? {
        let e = e?;
        let n = e.file_name().to_string_lossy().into_owned();
        // PCSX2 folder cards keep metadata beside the files.
        if n.starts_with("_pcsx2") || n.ends_with(".tmp") {
            continue;
        }
        let p = format!("{card}/{n}");
        if e.file_type()?.is_dir() {
            add_dir(&e.path(), &p, out)?;
        } else {
            out.insert(p, Node { is_dir: false, data: fs::read(e.path())? });
        }
    }
    Ok(())
}

// ---------- raw PS2 memory card images ----------

const MAGIC: &[u8] = b"Sony PS2 Memory Card Format ";
const DF_EXISTS: u16 = 0x8000;
const DF_DIR: u16 = 0x0020;
const DF_FILE: u16 = 0x0010;
const CHAIN_END: u32 = 0x7fff_ffff;

struct Card<'a> {
    data: &'a [u8],
    page_len: usize,
    /// Bytes per page in the file (page + ECC spare area when present).
    page_stride: usize,
    pages_per_cluster: usize,
    alloc_offset: u32,
    ifc: [u32; 32],
}

impl<'a> Card<'a> {
    fn open(data: &'a [u8]) -> Result<Card<'a>, String> {
        if data.len() < 0x154 || !data.starts_with(MAGIC) {
            return Err("not a PS2 memory card image".into());
        }
        let u16_at = |o: usize| u16::from_le_bytes([data[o], data[o + 1]]) as usize;
        let page_len = u16_at(0x28);
        let pages_per_cluster = u16_at(0x2a);
        let clusters = u32_at(data, 0x30) as usize;
        if page_len == 0 || pages_per_cluster == 0 || page_len > 4096 || pages_per_cluster > 16 {
            return Err("memory card image: bad superblock".into());
        }
        let pages = clusters * pages_per_cluster;
        // Raw dumps carry a spare area (ECC) after each page.
        let spare = page_len / 32;
        let page_stride = if data.len() >= pages * (page_len + spare) && spare > 0 {
            page_len + spare
        } else {
            page_len
        };
        let mut ifc = [0u32; 32];
        for (i, v) in ifc.iter_mut().enumerate() {
            *v = u32_at(data, 0x50 + 4 * i);
        }
        Ok(Card {
            data,
            page_len,
            page_stride,
            pages_per_cluster,
            alloc_offset: u32_at(data, 0x34),
            ifc,
        })
    }

    fn cluster_len(&self) -> usize {
        self.page_len * self.pages_per_cluster
    }

    /// An absolute cluster's bytes.
    fn cluster(&self, n: u32) -> Result<Vec<u8>, String> {
        let mut out = Vec::with_capacity(self.cluster_len());
        for p in 0..self.pages_per_cluster {
            let page = n as usize * self.pages_per_cluster + p;
            let at = page * self.page_stride;
            let b = self
                .data
                .get(at..at + self.page_len)
                .ok_or_else(|| format!("memory card image: cluster {n} past the end"))?;
            out.extend_from_slice(b);
        }
        Ok(out)
    }

    /// FAT entry of a cluster relative to the allocation area.
    fn fat(&self, rel: u32) -> Result<u32, String> {
        let per = (self.cluster_len() / 4) as u32;
        let fat_index = rel / per;
        let ind = self.ifc.get((fat_index / per) as usize).copied().ok_or("memory card image: FAT too large")?;
        let fat_cluster = u32_at(&self.cluster(ind)?, 4 * (fat_index % per) as usize);
        Ok(u32_at(&self.cluster(fat_cluster)?, 4 * (rel % per) as usize))
    }

    /// The bytes of a chain that starts at relative cluster `first`.
    fn chain(&self, first: u32, len: usize) -> Result<Vec<u8>, String> {
        let mut out = Vec::with_capacity(len);
        let mut c = first;
        let mut steps = 0;
        while out.len() < len {
            out.extend_from_slice(&self.cluster(self.alloc_offset + c)?);
            let next = self.fat(c)?;
            if next & 0x8000_0000 == 0 {
                return Err("memory card image: broken cluster chain".into());
            }
            let next = next & 0x7fff_ffff;
            if next == CHAIN_END {
                break;
            }
            c = next;
            steps += 1;
            if steps > 16_384 {
                return Err("memory card image: cluster chain loops".into());
            }
        }
        if out.len() < len {
            return Err("memory card image: file shorter than its entry".into());
        }
        out.truncate(len);
        Ok(out)
    }

    /// Entries of the directory whose own entry is `dir` (512 bytes).
    fn list(&self, dir: &[u8]) -> Result<Vec<Vec<u8>>, String> {
        let count = u32_at(dir, 4) as usize;
        let bytes = self.chain(u32_at(dir, 0x10), count * 512)?;
        Ok(bytes.chunks_exact(512).map(<[u8]>::to_vec).collect())
    }

    fn root(&self) -> Result<Vec<u8>, String> {
        // The root's "." entry, read with a length of one entry, gives the
        // real count.
        let rootdir = u32_at(self.data, 0x3c);
        let first = self.cluster(self.alloc_offset + rootdir)?;
        let mut e = first[..512].to_vec();
        e[0x10..0x14].copy_from_slice(&rootdir.to_le_bytes());
        Ok(e)
    }
}

fn u32_at(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
}

fn entry_name(e: &[u8]) -> String {
    let raw = &e[0x40..0x60];
    let end = raw.iter().position(|&c| c == 0).unwrap_or(raw.len());
    String::from_utf8_lossy(&raw[..end]).into_owned()
}

fn entry_mode(e: &[u8]) -> u16 {
    u16::from_le_bytes([e[0], e[1]])
}

/// This game's saves from a raw card image.
pub fn read_ps2_card(data: &[u8]) -> Result<Saves, String> {
    let card = Card::open(data)?;
    let root = card.root()?;
    let mut out = Saves::new();
    for e in card.list(&root)? {
        let mode = entry_mode(&e);
        let name = entry_name(&e);
        if mode & DF_EXISTS == 0 || mode & DF_DIR == 0 || !is_card_save_dir(&name) {
            continue;
        }
        let dir = format!("/{name}");
        out.insert(dir.clone(), Node { is_dir: true, data: Vec::new() });
        for f in card.list(&e)? {
            let fm = entry_mode(&f);
            let fname = entry_name(&f);
            if fm & DF_EXISTS == 0 || fm & DF_FILE == 0 || fname == "." || fname == ".." {
                continue;
            }
            let data = card.chain(u32_at(&f, 0x10), u32_at(&f, 4) as usize)?;
            out.insert(format!("{dir}/{fname}"), Node { is_dir: false, data });
        }
    }
    Ok(out)
}

// ---------- .psu exports ----------

/// A `.psu`: the directory's entry, then "." and "..", then each file's
/// entry followed by its bytes padded to 1 KB.
pub fn read_psu(data: &[u8]) -> Result<Saves, String> {
    let bad = || "not a valid .psu file".to_string();
    let head = data.get(..512).ok_or_else(bad)?;
    if entry_mode(head) & DF_DIR == 0 {
        return Err(bad());
    }
    let name = entry_name(head);
    if !is_card_save_dir(&name) {
        return Err(format!(".psu holds {name}, not a Shadow of Rome (BESLES-52950) save"));
    }
    let count = u32_at(head, 4) as usize;
    let dir = format!("/{name}");
    let mut out = Saves::new();
    out.insert(dir.clone(), Node { is_dir: true, data: Vec::new() });
    let mut at = 512;
    for _ in 0..count {
        let e = data.get(at..at + 512).ok_or_else(bad)?;
        at += 512;
        let mode = entry_mode(e);
        if mode & DF_FILE == 0 {
            continue; // "." and ".."
        }
        let len = u32_at(e, 4) as usize;
        let body = data.get(at..at + len).ok_or_else(bad)?.to_vec();
        at += len.div_ceil(1024) * 1024;
        out.insert(format!("{dir}/{}", entry_name(e)), Node { is_dir: false, data: body });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(mode: u16, len: u32, cluster: u32, name: &str) -> Vec<u8> {
        let mut e = vec![0u8; 512];
        e[0..2].copy_from_slice(&mode.to_le_bytes());
        e[4..8].copy_from_slice(&len.to_le_bytes());
        e[0x10..0x14].copy_from_slice(&cluster.to_le_bytes());
        e[0x40..0x40 + name.len()].copy_from_slice(name.as_bytes());
        e
    }

    /// A small formatted card, laid out as the PS2 does: superblock in
    /// cluster 0, indirect FAT in 8, FAT in 9, allocation from 41.
    fn make_card(files: &[(&str, Vec<u8>)], ecc: bool) -> Vec<u8> {
        const CL: usize = 1024;
        const CLUSTERS: usize = 8192;
        let mut img = vec![0xffu8; CL * CLUSTERS];
        let alloc = 41u32;
        let sb = &mut img[..CL];
        sb[..MAGIC.len()].copy_from_slice(MAGIC);
        sb[0x1c..0x23].copy_from_slice(b"1.2.0.0");
        sb[0x28..0x2a].copy_from_slice(&512u16.to_le_bytes());
        sb[0x2a..0x2c].copy_from_slice(&2u16.to_le_bytes());
        sb[0x2c..0x2e].copy_from_slice(&16u16.to_le_bytes());
        sb[0x30..0x34].copy_from_slice(&(CLUSTERS as u32).to_le_bytes());
        sb[0x34..0x38].copy_from_slice(&alloc.to_le_bytes());
        sb[0x3c..0x40].copy_from_slice(&0u32.to_le_bytes());
        sb[0x50..0x54].copy_from_slice(&8u32.to_le_bytes());
        // Indirect FAT -> FAT cluster 9 (enough for 256 clusters).
        img[8 * CL..8 * CL + 4].copy_from_slice(&9u32.to_le_bytes());
        let mut fat = vec![0x7fff_ffffu32; 256];
        let mut next = 0u32;
        let mut alloc_chain = |len: usize, fat: &mut Vec<u32>| -> (u32, Vec<u32>) {
            let n = len.div_ceil(CL).max(1);
            let cs: Vec<u32> = (0..n as u32).map(|i| next + i).collect();
            next += n as u32;
            for w in cs.windows(2) {
                fat[w[0] as usize] = 0x8000_0000 | w[1];
            }
            fat[*cs.last().unwrap() as usize] = 0xffff_ffff;
            (cs[0], cs)
        };
        let write = |img: &mut Vec<u8>, cs: &[u32], bytes: &[u8]| {
            for (i, c) in cs.iter().enumerate() {
                let at = (alloc + c) as usize * CL;
                let chunk = &bytes[(i * CL).min(bytes.len())..((i + 1) * CL).min(bytes.len())];
                img[at..at + chunk.len()].copy_from_slice(chunk);
            }
        };
        // Root: ".", "..", one directory.
        let (root0, root_cs) = alloc_chain(3 * 512, &mut fat);
        let dir_entries = 2 + files.len();
        let (dir0, dir_cs) = alloc_chain(dir_entries * 512, &mut fat);
        let mut dir_bytes = [entry(0x8427, dir_entries as u32, dir0, "."), entry(0xa426, 0, root0, "..")].concat();
        for (name, data) in files {
            let (c0, cs) = alloc_chain(data.len(), &mut fat);
            write(&mut img, &cs, data);
            dir_bytes.extend(entry(0x8497, data.len() as u32, c0, name));
        }
        let root = [
            entry(0x8427, 3, root0, "."),
            entry(0xa426, 0, 0, ".."),
            entry(0x8427, dir_entries as u32, dir0, "BESLES-52950SOR"),
        ]
        .concat();
        write(&mut img, &root_cs, &root);
        write(&mut img, &dir_cs, &dir_bytes);
        for (i, v) in fat.iter().enumerate() {
            img[9 * CL + 4 * i..9 * CL + 4 * i + 4].copy_from_slice(&v.to_le_bytes());
        }
        if !ecc {
            return img;
        }
        img.chunks(512).flat_map(|p| p.iter().copied().chain([0u8; 16])).collect()
    }

    fn files() -> Vec<(&'static str, Vec<u8>)> {
        vec![
            ("icon.sys", vec![1u8; 964]),
            ("BESLES-52950SOR", (0..52516u32).map(|i| (i * 7) as u8).collect()),
        ]
    }

    #[test]
    fn reads_raw_cards_with_and_without_ecc() {
        for ecc in [false, true] {
            let img = make_card(&files(), ecc);
            let saves = read_ps2_card(&img).unwrap();
            assert!(saves["/BESLES-52950SOR"].is_dir);
            for (n, d) in files() {
                assert_eq!(saves[&format!("/BESLES-52950SOR/{n}")].data, d, "{n} ecc={ecc}");
            }
        }
    }

    #[test]
    fn reads_psu() {
        let mut psu = entry(0x8427, 4, 0, "BESLES-52950SOR");
        psu.extend(entry(0x8427, 0, 0, "."));
        psu.extend(entry(0x8427, 0, 0, ".."));
        for (n, d) in files() {
            psu.extend(entry(0x8497, d.len() as u32, 0, n));
            let mut body = d.clone();
            body.resize(d.len().div_ceil(1024) * 1024, 0xff);
            psu.extend(body);
        }
        let saves = read_psu(&psu).unwrap();
        assert_eq!(saves.len(), 3);
        assert_eq!(saves["/BESLES-52950SOR/icon.sys"].data, vec![1u8; 964]);
    }

    #[test]
    fn reads_folder_cards() {
        let d = std::env::temp_dir().join(format!("sor-import-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(d.join("BESLES-52950SOR")).unwrap();
        fs::create_dir_all(d.join("BASLUS-00000XYZ")).unwrap();
        fs::write(d.join("BESLES-52950SOR/icon.sys"), [3]).unwrap();
        fs::write(d.join("BESLES-52950SOR/_pcsx2_meta"), [0]).unwrap();
        let saves = read_any(&d).unwrap();
        assert_eq!(saves.len(), 2);
        assert!(saves.contains_key("/BESLES-52950SOR/icon.sys"));
        let _ = fs::remove_dir_all(&d);
    }
}

#[cfg(test)]
mod real_files {
    /// `SOR_TEST_IMPORT=<card or .psu> SOR_TEST_IMPORT_REF=<folder with BESLES-52950SOR>`
    #[test]
    fn matches_reference_folder() {
        let (Ok(src), Ok(reference)) = (std::env::var("SOR_TEST_IMPORT"), std::env::var("SOR_TEST_IMPORT_REF")) else {
            return;
        };
        for s in src.split(',') {
            let got = super::read_any(std::path::Path::new(s)).unwrap();
            let want = super::read_any(std::path::Path::new(&reference)).unwrap();
            assert_eq!(got, want, "{s}");
            eprintln!("{s}: {} entries match", got.len());
        }
    }
}
