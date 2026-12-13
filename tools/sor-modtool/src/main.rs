//! `sor-modtool`: helps make mods for Shadow of Rome: Reforged.
//!
//! ```text
//! sor-modtool list    GAME.iso                     every file: asset ID, sectors, kind
//! sor-modtool extract GAME.iso OUT [ID ...]        files as OUT/IMAGE0/0123.bin (all if no IDs)
//! sor-modtool unlink  FILE.bin OUTDIR              split a LINK pack into its parts
//! sor-modtool link    DIR FILE.bin                 rebuild a LINK pack from unlink's folder
//! sor-modtool find    TEXT                         game functions whose name contains TEXT
//! sor-modtool new     MOD-ID [DIR]                 start a mod folder (default mods/MOD-ID)
//! ```
//!
//! Everything read comes from your own disc image; nothing is bundled.

#![forbid(unsafe_code)]

use std::path::{Path, PathBuf};

use sor_machine::disc::FileDisc;
use sor_mod::vfs::{self, AssetId, Catalogue};
use sor_platform::cdvd::Disc;

fn die(msg: &str) -> ! {
    eprintln!("sor-modtool: {msg}");
    std::process::exit(1)
}

fn catalogue(iso: &Path) -> (FileDisc, Catalogue) {
    let mut disc = FileDisc::open(iso).unwrap_or_else(|e| die(&format!("{}: {e}", iso.display())));
    // SOR_ELF: read the tables from this executable instead of the disc's.
    let elf = match std::env::var_os("SOR_ELF") {
        Some(p) => std::fs::read(&p).unwrap_or_else(|e| die(&format!("SOR_ELF: {e}"))),
        None => {
            let path = sor_machine::disc::boot_path(&mut disc)
                .unwrap_or_else(|| die("no BOOT2 in SYSTEM.CNF"));
            sor_machine::disc::read_file(&mut disc, &path)
                .unwrap_or_else(|| die("boot file not on the disc"))
        }
    };
    let mut ram = sor_machine::Ram::new();
    sor_machine::mem::load_elf(&mut ram, &elf).unwrap_or_else(|e| die(&e));
    let cat = Catalogue::read(&mut disc, &mut ram).unwrap_or_else(|e| die(&e));
    (disc, cat)
}

/// A short name for what a file holds, from its first bytes.
fn kind(head: &[u8]) -> String {
    let tag: String = head
        .iter()
        .take(4)
        .map(|&b| if b.is_ascii_graphic() { b as char } else { '.' })
        .collect();
    match head {
        [b'L', b'I', b'N', b'K', n, ..] => format!("LINK pack, {n} parts"),
        [0, 0, 1, 0xba, ..] => "MPEG-2 movie (PSS)".into(),
        _ if head.iter().take(16).all(|&b| b == 0) => "data (starts with zeros)".into(),
        _ => format!("data ({tag})"),
    }
}

/// One part of a LINK pack: (link type, group, id, type, custom, data).
struct Part {
    info: [u8; 4],
    custom: u32,
    data: Vec<u8>,
}

fn parse_link(b: &[u8]) -> Result<(u8, Vec<Part>), String> {
    if b.len() < 8 || &b[..4] != b"LINK" {
        return Err("not a LINK pack (no LINK at the start)".into());
    }
    let n = b[4] as usize;
    let version = b[5];
    let mut parts = Vec::new();
    for i in 0..n {
        let e = 8 + i * 16;
        let r = b.get(e..e + 16).ok_or("pack table cut short")?;
        let ofs = u32::from_le_bytes([r[4], r[5], r[6], r[7]]) as usize;
        let size = u32::from_le_bytes([r[8], r[9], r[10], r[11]]) as usize;
        let custom = u32::from_le_bytes([r[12], r[13], r[14], r[15]]);
        let data = b
            .get(ofs..ofs + size)
            .ok_or_else(|| format!("part {i} runs past the end"))?
            .to_vec();
        parts.push(Part {
            info: [r[0], r[1], r[2], r[3]],
            custom,
            data,
        });
    }
    Ok((version, parts))
}

/// Rebuilds a pack: header, table, then each part on a 16-byte boundary,
/// the whole padded to whole sectors (as the originals are).
fn build_link(version: u8, parts: &[Part]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(b"LINK");
    out.push(parts.len() as u8);
    out.push(version);
    out.extend_from_slice(&[0, 0]);
    let mut ofs = (8 + parts.len() * 16).div_ceil(16) * 16;
    let mut table = Vec::new();
    for p in parts {
        table.extend_from_slice(&p.info);
        table.extend_from_slice(&(ofs as u32).to_le_bytes());
        table.extend_from_slice(&(p.data.len() as u32).to_le_bytes());
        table.extend_from_slice(&p.custom.to_le_bytes());
        ofs = (ofs + p.data.len()).div_ceil(16) * 16;
    }
    out.extend_from_slice(&table);
    for p in parts {
        out.resize(out.len().div_ceil(16) * 16, 0);
        out.extend_from_slice(&p.data);
    }
    out.resize(out.len().div_ceil(2048).max(1) * 2048, 0);
    out
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let a = |i: usize, what: &str| -> String {
        args.get(i)
            .cloned()
            .unwrap_or_else(|| die(&format!("missing {what} (run without arguments for help)")))
    };
    match args.first().map(String::as_str) {
        Some("list") => {
            let (mut disc, cat) = catalogue(Path::new(&a(1, "GAME.iso")));
            println!("{:<12} {:>9} {:>8}  kind", "asset", "lsn", "sectors");
            for id in cat.ids() {
                let (lsn, n) = cat.locate(id).unwrap_or_default();
                let mut s = [0u8; 2048];
                let head = if disc.read_sector(lsn, &mut s) {
                    kind(&s[..16])
                } else {
                    "?".into()
                };
                println!("{:<12} {lsn:>9} {n:>8}  {head}", id.to_string());
            }
        }
        Some("extract") => {
            let (mut disc, cat) = catalogue(Path::new(&a(1, "GAME.iso")));
            let out = PathBuf::from(a(2, "OUT folder"));
            let ids: Vec<AssetId> = if args.len() > 3 {
                args[3..]
                    .iter()
                    .map(|s| {
                        AssetId::parse(s).unwrap_or_else(|| {
                            die(&format!("{s}: not an asset ID such as IMAGE0/123"))
                        })
                    })
                    .collect()
            } else {
                cat.ids().collect()
            };
            for id in ids {
                let data = vfs::read_original(&mut disc, &cat, id)
                    .unwrap_or_else(|| die(&format!("{id}: read failed")));
                let p = out.join(id.to_string() + ".bin");
                if let Some(d) = p.parent() {
                    std::fs::create_dir_all(d).unwrap_or_else(|e| die(&e.to_string()));
                }
                std::fs::write(&p, &data).unwrap_or_else(|e| die(&format!("{}: {e}", p.display())));
                println!("{id}: {} bytes -> {}", data.len(), p.display());
            }
        }
        Some("unlink") => {
            let file = a(1, "FILE.bin");
            let dir = PathBuf::from(a(2, "OUTDIR"));
            let b = std::fs::read(&file).unwrap_or_else(|e| die(&format!("{file}: {e}")));
            let (version, parts) = parse_link(&b).unwrap_or_else(|e| die(&e));
            std::fs::create_dir_all(&dir).unwrap_or_else(|e| die(&e.to_string()));
            let mut list = format!("# LINK pack, version {version}. `sor-modtool link` rebuilds it from this list.\nversion = {version}\n");
            for (i, p) in parts.iter().enumerate() {
                let name = format!(
                    "{i:02}_{:02x}{:02x}{:02x}{:02x}.bin",
                    p.info[0], p.info[1], p.info[2], p.info[3]
                );
                std::fs::write(dir.join(&name), &p.data).unwrap_or_else(|e| die(&e.to_string()));
                let cpk = if p.data.starts_with(b"CPK0") {
                    "  # compressed (CPK0)"
                } else {
                    ""
                };
                list.push_str(&format!(
                    "part = {name} {:02x}{:02x}{:02x}{:02x} {:08x}{cpk}\n",
                    p.info[0], p.info[1], p.info[2], p.info[3], p.custom
                ));
                println!("{name}: {} bytes{cpk}", p.data.len());
            }
            std::fs::write(dir.join("link.txt"), list).unwrap_or_else(|e| die(&e.to_string()));
        }
        Some("link") => {
            let dir = PathBuf::from(a(1, "DIR"));
            let out = a(2, "FILE.bin");
            let list = std::fs::read_to_string(dir.join("link.txt"))
                .unwrap_or_else(|e| die(&format!("link.txt: {e}")));
            let mut version = 1u8;
            let mut parts = Vec::new();
            for l in list
                .lines()
                .map(|l| l.split('#').next().unwrap_or("").trim())
            {
                if let Some(v) = l.strip_prefix("version =") {
                    version = v.trim().parse().unwrap_or_else(|_| die("bad version"));
                } else if let Some(r) = l.strip_prefix("part =") {
                    let f: Vec<&str> = r.split_whitespace().collect();
                    if f.len() != 3 {
                        die(&format!("link.txt: `{l}`: want `part = FILE INFO CUSTOM`"));
                    }
                    let info = u32::from_str_radix(f[1], 16)
                        .unwrap_or_else(|_| die("bad info"))
                        .to_be_bytes();
                    let custom =
                        u32::from_str_radix(f[2], 16).unwrap_or_else(|_| die("bad custom"));
                    let data = std::fs::read(dir.join(f[0]))
                        .unwrap_or_else(|e| die(&format!("{}: {e}", f[0])));
                    parts.push(Part { info, custom, data });
                }
            }
            if parts.is_empty() || parts.len() > 255 {
                die("link.txt lists no parts (or more than 255)");
            }
            let b = build_link(version, &parts);
            std::fs::write(&out, &b).unwrap_or_else(|e| die(&e.to_string()));
            println!("{out}: {} parts, {} bytes", parts.len(), b.len());
        }
        Some("find") => {
            let t = a(1, "TEXT");
            let hits = sor_mod::find_functions(&t);
            for (addr, name) in &hits {
                println!("{addr:#08x}  {name}");
            }
            println!("{} functions", hits.len());
        }
        Some("new") => {
            let id = a(1, "MOD-ID");
            let dir = args
                .get(2)
                .map(PathBuf::from)
                .unwrap_or_else(|| Path::new("mods").join(&id));
            if dir.join("mod.toml").exists() {
                die(&format!("{} already has a mod.toml", dir.display()));
            }
            for sub in ["files/IMAGE0", "textures"] {
                std::fs::create_dir_all(dir.join(sub)).unwrap_or_else(|e| die(&e.to_string()));
            }
            let toml = format!(
                "[mod]\nid = \"{id}\"\nname = \"{id}\"\nversion = \"0.1.0\"\nauthor = \"\"\ndescription = \"\"\n\
                 # true if it changes gameplay (not just looks or sound)\ngameplay = false\napi = {}\n\n\
                 # Replace game files: put them in files/IMAGE0/0123.bin (see sor-modtool list).\n\
                 # Replace textures: put <id>.png files in textures/ (see dump_textures in mods.ini).\n\n\
                 # A WebAssembly script (see mods-sdk/README.md):\n# [script]\n# wasm = \"{}.wasm\"\n\
                 # [[hook]]\n# function = \"classTASK::manager\"\n# after = \"after_tick\"\n\n[config]\n",
                sor_mod::API_VERSION,
                id.replace('-', "_")
            );
            std::fs::write(dir.join("mod.toml"), toml).unwrap_or_else(|e| die(&e.to_string()));
            println!("made {}", dir.display());
        }
        _ => {
            println!(
                "sor-modtool: helps make mods for Shadow of Rome: Reforged\n\n  \
                 list    GAME.iso                  every file: asset ID, sectors, kind\n  \
                 extract GAME.iso OUT [ID ...]     files as OUT/IMAGE0/0123.bin (all if no IDs)\n  \
                 unlink  FILE.bin OUTDIR           split a LINK pack into its parts\n  \
                 link    DIR FILE.bin              rebuild a LINK pack from unlink's folder\n  \
                 find    TEXT                      game functions whose name contains TEXT\n  \
                 new     MOD-ID [DIR]              start a mod folder (default mods/MOD-ID)"
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn link_round_trip() {
        let parts = vec![
            Part {
                info: [0x91, 0x23, 0x11, 1],
                custom: 0,
                data: vec![1; 0x209b0],
            },
            Part {
                info: [0x9a, 0x23, 0x11, 1],
                custom: 7,
                data: vec![2; 0x30],
            },
        ];
        let b = build_link(1, &parts);
        // Same layout as the original pack at IMAGE0/0000.
        assert_eq!(&b[..8], b"LINK\x02\x01\0\0");
        assert_eq!(u32::from_le_bytes(b[12..16].try_into().unwrap()), 0x30);
        assert_eq!(u32::from_le_bytes(b[28..32].try_into().unwrap()), 0x209e0);
        assert_eq!(b.len() % 2048, 0);
        let (v, back) = parse_link(&b).unwrap();
        assert_eq!(v, 1);
        assert_eq!(back.len(), 2);
        assert_eq!(back[1].custom, 7);
        assert_eq!(back[1].data, parts[1].data);
        assert_eq!(build_link(v, &back), b);
    }
}
