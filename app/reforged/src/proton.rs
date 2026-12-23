//! Running under Wine or Proton (Steam Deck, Linux), and on a Steam Deck.

use std::path::{Path, PathBuf};

/// The Windows exe runs under Wine or Proton. Wine puts its own programs in
/// system32; Windows has none of them.
pub fn wine() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        cfg!(windows) && {
            let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\windows".into());
            let sys = Path::new(&root).join("system32");
            ["winecfg.exe", "winemenubuilder.exe"].iter().any(|f| sys.join(f).is_file())
        }
    })
}

/// On a Steam Deck: Steam sets `SteamDeck=1` for every game it starts
/// there, and Proton hands it on.
pub fn steam_deck() -> bool {
    std::env::var("SteamDeck").is_ok_and(|v| v.trim() == "1")
}

/// The player's Linux home folder as Wine shows it (`Z:\home\deck`).
fn home() -> Option<PathBuf> {
    let v = std::env::var("WINEHOMEDIR").ok()?;
    Some(PathBuf::from(v.trim_start_matches("\\??\\").replacen("unix\\", "Z:\\", 1)))
}

/// Folders where a disc image is looked for: beside the game, then the
/// Linux Downloads, Desktop and home folders, then any memory card.
fn iso_folders(game: &Path) -> Vec<PathBuf> {
    let mut v = vec![game.to_path_buf()];
    if let Some(h) = home() {
        v.extend([h.join("Downloads"), h.join("Desktop"), h]);
    }
    // SteamOS mounts cards at /run/media/NAME or /run/media/USER/NAME.
    let subs = |d: &Path| -> Vec<PathBuf> {
        std::fs::read_dir(d).map(|r| r.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect()).unwrap_or_default()
    };
    for a in subs(Path::new("Z:\\run\\media")) {
        for b in subs(&a) {
            v.push(b.join("Downloads"));
            v.push(b);
        }
        v.push(a);
    }
    v
}

/// The first disc image in the usual places that is the right game, so a
/// first install needs no file window (those want a mouse).
pub fn find_iso(game: &Path) -> Option<PathBuf> {
    iso_in(&iso_folders(game), &|p| sor_install::check(p).is_ok())
}

/// The first .iso in `folders` large enough to be a DVD that `good` takes.
fn iso_in(folders: &[PathBuf], good: &dyn Fn(&Path) -> bool) -> Option<PathBuf> {
    for d in folders {
        let Ok(r) = std::fs::read_dir(d) else { continue };
        let mut isos: Vec<PathBuf> = r
            .flatten()
            .filter(|e| e.metadata().is_ok_and(|m| m.is_file() && m.len() > MIN_ISO))
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("iso")))
            .collect();
        isos.sort();
        if let Some(p) = isos.into_iter().find(|p| good(p)) {
            return Some(p);
        }
    }
    None
}

/// The game's disc is 4.7 GB; smaller files need no look inside.
#[cfg(not(test))]
const MIN_ISO: u64 = 4_000_000_000;
#[cfg(test)]
const MIN_ISO: u64 = 3;

/// The local time zone's offset from UTC now, in seconds, from Linux's own
/// time zone file (Wine has no PowerShell to ask).
#[cfg_attr(not(windows), allow(dead_code))]
pub fn utc_offset(now: i64) -> Option<i64> {
    let file = std::fs::read("Z:\\etc\\localtime").ok()?;
    tz_offset(&file, now)
}

/// The offset at `now` in a TZif file (RFC 8536), from the transitions it
/// lists.
fn tz_offset(f: &[u8], now: i64) -> Option<i64> {
    let head = |at: usize| -> Option<[usize; 6]> {
        if f.get(at..at + 4)? != b"TZif" {
            return None;
        }
        let mut n = [0; 6];
        for (i, v) in n.iter_mut().enumerate() {
            *v = u32::from_be_bytes(f.get(at + 20 + i * 4..at + 24 + i * 4)?.try_into().ok()?) as usize;
        }
        Some(n)
    };
    // Counts: UT marks, standard marks, leap seconds, times, types, names.
    let [ut, std, leap, times, types, names] = head(0)?;
    // Version 2 and later repeat it all with 64-bit times.
    let (at, wide) = if *f.get(4)? >= b'2' { (44 + times * 5 + types * 6 + names + leap * 8 + std + ut, 8) } else { (0, 4) };
    let [_, _, _, times, types, _] = head(at)?;
    let t0 = at + 44;
    let mut kind = None;
    for i in 0..times {
        let b = f.get(t0 + i * wide..t0 + (i + 1) * wide)?;
        let t = if wide == 8 { i64::from_be_bytes(b.try_into().ok()?) } else { i64::from(i32::from_be_bytes(b.try_into().ok()?)) };
        if t > now {
            break;
        }
        kind = Some(*f.get(t0 + times * wide + i)? as usize);
    }
    let kinds = t0 + times * (wide + 1);
    let k = kind.unwrap_or(0);
    if k >= types {
        return None;
    }
    let b = f.get(kinds + k * 6..kinds + k * 6 + 4)?;
    Some(i64::from(i32::from_be_bytes(b.try_into().ok()?)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_zone_file_gives_the_offset() {
        // Two types (UTC+1 standard, UTC+2 summer), changes at 100 and 200,
        // as a version 2 file: an empty first part, then the 64-bit part.
        let part = |times: &[(i64, u8)], types: &[(i32, u8)]| {
            let mut v = b"TZif2".to_vec();
            v.extend([0; 15]);
            for n in [0u32, 0, 0, times.len() as u32, types.len() as u32, 4] {
                v.extend(n.to_be_bytes());
            }
            v.extend(times.iter().flat_map(|t| t.0.to_be_bytes()));
            v.extend(times.iter().map(|t| t.1));
            for t in types {
                v.extend(t.0.to_be_bytes());
                v.extend([t.1, 0]);
            }
            v.extend(b"CET\0");
            v
        };
        let mut f = part(&[], &[(0, 0)]);
        f.extend(part(&[(100, 1), (200, 0)], &[(3600, 0), (7200, 1)]));
        assert_eq!(tz_offset(&f, 50), Some(3600));
        assert_eq!(tz_offset(&f, 150), Some(7200));
        assert_eq!(tz_offset(&f, 250), Some(3600));
        assert_eq!(tz_offset(b"nonsense", 0), None);
        assert_eq!(tz_offset(&f[..60], 0), None);
    }

    #[test]
    fn finds_the_right_disc_image() {
        let d = std::env::temp_dir().join(format!("sor-iso-test-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        for (n, t) in [("a.iso", "other game"), ("b.ISO", "rome"), ("c.txt", "rome"), ("d.iso", "x")] {
            std::fs::write(d.join(n), t).unwrap();
        }
        let good = |p: &Path| std::fs::read(p).unwrap() == b"rome";
        assert_eq!(iso_in(&[d.join("missing"), d.clone()], &good), Some(d.join("b.ISO")));
        assert_eq!(iso_in(&[d.clone()], &|_| false), None);
        let _ = std::fs::remove_dir_all(&d);
    }
}
