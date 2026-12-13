//! Snapshot saves on the PC: save anywhere (F5) and load it back (F6).
//!
//! A snapshot file holds the whole running game as `sor-machine` captures
//! it between two frames (memory, platform, sound modules, every guest
//! thread's parked call chain) plus the graphics front end's state (VU1 and
//! GS memory), so loading puts back exactly the moment it was taken. The
//! game's own memory-card saves are separate and are never rolled back by
//! loading a snapshot.
//!
//! File layout (little-endian):
//! * `SORSNAP1` magic, then format version (u32), flags (u32, 0);
//! * when it was taken (u64, seconds since 1970) and the game frame (u64);
//! * CRC-32 (u32) and length (u64) of the uncompressed body;
//! * the body, deflate-compressed: game part length (u32), game part,
//!   front-end part length (u32), front-end part.
//!
//! Files are written atomically (a temporary file renamed over the old
//! one), and the previous quick save is kept as `quick.prev.sorsnap`.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};

const MAGIC: &[u8; 8] = b"SORSNAP1";
const VERSION: u32 = 1;
const HEADER: usize = 8 + 4 + 4 + 8 + 8 + 4 + 8;

/// Where snapshots go: `snapshots` in the save folder (beside `card1/`,
/// `card1.manifest` and `backups/`).
pub fn dir(save_dir: Option<&Path>) -> PathBuf {
    match save_dir {
        Some(d) => d.join("snapshots"),
        None => PathBuf::from("snapshots"),
    }
}

/// The quick-save slot.
pub fn quick(dir: &Path) -> PathBuf {
    dir.join("quick.sorsnap")
}

/// Builds the file bytes.
pub fn encode(game: &[u8], frontend: &[u8], frame: u64) -> Vec<u8> {
    let mut body = Vec::with_capacity(game.len() + frontend.len() + 8);
    body.extend_from_slice(&(game.len() as u32).to_le_bytes());
    body.extend_from_slice(game);
    body.extend_from_slice(&(frontend.len() as u32).to_le_bytes());
    body.extend_from_slice(frontend);
    let mut crc = flate2::Crc::new();
    crc.update(&body);
    let when = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let mut out = Vec::with_capacity(body.len() / 3);
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&VERSION.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&when.to_le_bytes());
    out.extend_from_slice(&frame.to_le_bytes());
    out.extend_from_slice(&crc.sum().to_le_bytes());
    out.extend_from_slice(&(body.len() as u64).to_le_bytes());
    let mut z = flate2::write::DeflateEncoder::new(out, flate2::Compression::fast());
    // Writing to a Vec cannot fail.
    let _ = z.write_all(&body);
    z.finish().unwrap_or_default()
}

/// What a snapshot file's header says, without reading the body (for a
/// save list): when it was taken (seconds since 1970) and the game frame.
pub fn info(path: &Path) -> Option<(u64, u64)> {
    let mut h = [0u8; HEADER];
    std::fs::File::open(path).ok()?.read_exact(&mut h).ok()?;
    if &h[..8] != MAGIC || u32::from_le_bytes(h[8..12].try_into().ok()?) != VERSION {
        return None;
    }
    Some((u64::from_le_bytes(h[16..24].try_into().ok()?), u64::from_le_bytes(h[24..32].try_into().ok()?)))
}

/// The two parts of a snapshot file, checked.
pub fn decode(file: &[u8]) -> Result<(Vec<u8>, Vec<u8>), String> {
    if file.len() < HEADER || &file[..8] != MAGIC {
        return Err("not a snapshot file".into());
    }
    let u32_at = |a: usize| u32::from_le_bytes(file[a..a + 4].try_into().unwrap_or([0; 4]));
    let u64_at = |a: usize| u64::from_le_bytes(file[a..a + 8].try_into().unwrap_or([0; 8]));
    let version = u32_at(8);
    if version != VERSION {
        return Err(format!("snapshot format {version} is not supported"));
    }
    let crc = u32_at(32);
    let len = u64_at(36);
    if len > 1 << 30 {
        return Err("snapshot file is damaged".into());
    }
    let mut body = Vec::with_capacity(len as usize);
    flate2::read::DeflateDecoder::new(&file[HEADER..])
        .take(len)
        .read_to_end(&mut body)
        .map_err(|_| "snapshot file is damaged".to_string())?;
    let mut c = flate2::Crc::new();
    c.update(&body);
    if body.len() as u64 != len || c.sum() != crc {
        return Err("snapshot file is damaged (checksum)".into());
    }
    let part = |at: usize| -> Result<(usize, usize), String> {
        let n = body
            .get(at..at + 4)
            .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize)
            .ok_or("snapshot file is damaged")?;
        if at + 4 + n > body.len() {
            return Err("snapshot file is damaged".into());
        }
        Ok((at + 4, at + 4 + n))
    };
    let (a, b) = part(0)?;
    let (c2, d) = part(b)?;
    Ok((body[a..b].to_vec(), body[c2..d].to_vec()))
}

/// Writes `bytes` to `path` atomically, keeping the old file as
/// `<name>.prev.sorsnap`.
pub fn write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    let tmp = path.with_extension("tmp");
    {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
    }
    if path.exists() {
        let prev = path.with_extension("prev.sorsnap");
        let _ = std::fs::rename(path, prev);
        // Its picture (see `SaveBrowser::snapshot_thumb`) goes with it.
        let png = path.with_extension("png");
        if png.exists() {
            let _ = std::fs::rename(&png, path.with_extension("prev.png"));
        }
    }
    std::fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_and_damage() {
        let game = vec![7u8; 100_000];
        let fe = b"front".to_vec();
        let f = encode(&game, &fe, 42);
        assert_eq!(decode(&f).unwrap(), (game, fe));
        let mut bad = f.clone();
        let n = bad.len();
        bad[n - 3] ^= 0x55;
        assert!(decode(&bad).is_err());
        assert!(decode(b"nope").is_err());
    }

    #[test]
    fn folder_in_save_root() {
        // The save folder root holds card1/, card1.manifest, backups/ and
        // snapshots/.
        assert_eq!(dir(Some(Path::new("saves"))), Path::new("saves").join("snapshots"));
        assert_eq!(dir(Some(Path::new("x/root"))), Path::new("x/root").join("snapshots"));
        assert_eq!(dir(None), PathBuf::from("snapshots"));
    }
}
