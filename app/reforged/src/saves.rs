//! Where the saves live, and importing saves from PCSX2.
//!
//! Settings are in `saves.ini` beside `display.ini` (written with the
//! defaults on first run):
//!
//! ```text
//! folder = portable    # portable | user | a folder of your choice
//! backups = 10         # earlier copies of the card kept (0 = none)
//! ```
//!
//! `portable` (the default) is `saves` beside the game's exe. While the exe
//! is still inside Cargo's `target` folder that means `saves` beside
//! `target`, so `cargo clean` never deletes saves. `user` is
//! `Saved Games\Shadow of Rome Reforged` in your user folder on Windows
//! (`~/.local/share/shadow-of-rome-reforged` elsewhere). Saves from the first
//! builds (`saves` in the folder the game was started from) are copied over
//! on first run.

use std::path::{Path, PathBuf};

use sor_machine::import;
use sor_machine::savedir::{SaveStore, DEFAULT_BACKUPS};

pub const FILE: &str = "saves.ini";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveSettings {
    /// `None`: the default folder.
    pub folder: Option<PathBuf>,
    pub portable: bool,
    pub backups: usize,
    /// More than ten saves (see `display::SaveChoice::more_saves`).
    pub more_saves: bool,
}

impl Default for SaveSettings {
    fn default() -> Self {
        SaveSettings { folder: None, portable: true, backups: DEFAULT_BACKUPS, more_saves: true }
    }
}

impl SaveSettings {
    /// Reads `saves.ini` in `dir`, writing it with the defaults if missing.
    pub fn load(dir: &Path) -> SaveSettings {
        let path = dir.join(FILE);
        let mut s = SaveSettings::default();
        match std::fs::read_to_string(&path) {
            Ok(text) => {
                for line in text.lines() {
                    let line = line.split('#').next().unwrap_or("").trim();
                    let Some((k, v)) = line.split_once('=') else { continue };
                    let v = v.trim();
                    match k.trim().to_ascii_lowercase().as_str() {
                        "folder" => match v.to_ascii_lowercase().as_str() {
                            "" | "default" | "portable" => (s.folder, s.portable) = (None, true),
                            "user" => (s.folder, s.portable) = (None, false),
                            _ => (s.folder, s.portable) = (Some(PathBuf::from(v.trim_matches('"'))), false),
                        },
                        "backups" => s.backups = v.parse().unwrap_or(s.backups),
                        "more_saves" => s.more_saves = !matches!(v.to_ascii_lowercase().as_str(), "off" | "false" | "0"),
                        _ => {}
                    }
                }
            }
            Err(_) => {
                let _ = std::fs::write(&path, s.to_ini());
            }
        }
        s
    }

    pub fn to_ini(&self) -> String {
        let folder = if self.portable {
            "portable".to_string()
        } else {
            self.folder.as_ref().map_or("user".into(), |p| p.display().to_string())
        };
        format!(
            "# Shadow of Rome: Reforged save settings\n\
             # folder: portable (saves beside the game), user (Saved Games\\Shadow of Rome Reforged) or a folder path\n\
             folder = {folder}\n\
             # earlier copies of your saves kept in the backups folder (0 = none)\n\
             backups = {}\n\
             # more than 10 saves: on moves the oldest save to the shelf folder when all 10 are used; off = the game asks which to overwrite\n\
             more_saves = {}\n",
            self.backups,
            if self.more_saves { "on" } else { "off" }
        )
    }

    /// The save folder these settings name (`game_dir`: the game's folder,
    /// see [`game_dir`]).
    pub fn resolve(&self, game_dir: &Path) -> PathBuf {
        if self.portable {
            return game_dir.join("saves");
        }
        if let Some(f) = &self.folder {
            return if f.is_absolute() { f.clone() } else { game_dir.join(f) };
        }
        default_folder().unwrap_or_else(|| game_dir.join("saves"))
    }
}

/// The folder of the game's exe; while the exe is a Cargo build
/// (`.../target/<profile>/reforged.exe`), the folder that holds `target`.
pub fn game_dir() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?.to_path_buf();
    from_exe_dir(&dir)
}

fn from_exe_dir(dir: &Path) -> Option<PathBuf> {
    let mut p = dir;
    for _ in 0..3 {
        if p.file_name().is_some_and(|n| n == "target") && p.parent().is_some_and(|q| q.join("Cargo.toml").exists()) {
            return p.parent().map(Path::to_path_buf);
        }
        p = p.parent()?;
    }
    Some(dir.to_path_buf())
}

/// `%USERPROFILE%\Saved Games\Shadow of Rome Reforged` on Windows;
/// `$XDG_DATA_HOME/shadow-of-rome-reforged` (or `~/.local/share/...`) elsewhere.
pub fn default_folder() -> Option<PathBuf> {
    if cfg!(windows) {
        let home = std::env::var_os("USERPROFILE")?;
        return Some(PathBuf::from(home).join("Saved Games").join("Shadow of Rome Reforged"));
    }
    if let Some(x) = std::env::var_os("XDG_DATA_HOME").filter(|x| !x.is_empty()) {
        return Some(PathBuf::from(x).join("shadow-of-rome-reforged"));
    }
    let home = std::env::var_os("HOME")?;
    Some(PathBuf::from(home).join(".local/share/shadow-of-rome-reforged"))
}

/// Copies saves from the first builds (`<game>/saves/BESLES-...`) into a new
/// save folder that has none yet. The old copy is left where it is.
pub fn migrate_old(game_dir: &Path, to: &Path) -> Option<String> {
    let old = game_dir.join("saves");
    if same(&old, to) || !old.is_dir() {
        return None;
    }
    let has_new = to.join(sor_machine::savedir::CARD_DIR).is_dir()
        && std::fs::read_dir(to.join(sor_machine::savedir::CARD_DIR)).is_ok_and(|mut d| d.next().is_some());
    if has_new {
        return None;
    }
    let saves = import::read_folder(&old).ok()?;
    if saves.values().all(|n| n.is_dir) {
        return None;
    }
    let mut store = SaveStore::new(to, 0);
    store.replace_saves(&saves).ok()?;
    Some(format!("[saves] copied your saves from {} to {}", old.display(), to.display()))
}

fn same(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(x), Ok(y)) => x == y,
        _ => a == b,
    }
}

/// `--import-saves`: replaces the game's saves in `folder` with the ones in
/// `from` (a PCSX2 card file, a folder card, a .psu or a folder), keeping a
/// backup of what was there.
pub fn import(from: &Path, folder: &Path, backups: usize) -> Result<String, String> {
    let saves = import::read_any(from)?;
    let mut store = SaveStore::new(folder, backups.max(1));
    store
        .replace_saves(&saves)
        .map_err(|e| format!("could not write {}: {e}", folder.display()))?;
    let files: Vec<String> = saves
        .iter()
        .filter(|(_, n)| !n.is_dir)
        .map(|(p, n)| format!("  {p} ({} bytes)", n.data.len()))
        .collect();
    let mut msg = format!(
        "Imported {} file(s) from {}\ninto {}\n{}",
        files.len(),
        from.display(),
        store.card_dir().display(),
        files.join("\n")
    );
    if let Some(b) = store.list_backups().ok().and_then(|v| v.into_iter().next()) {
        if store.notes.iter().any(|n| n.contains("backup")) {
            msg.push_str(&format!("\nYour previous saves were backed up to {}", b.display()));
        }
    }
    Ok(msg)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ini_round_trip_and_resolve() {
        let d = std::env::temp_dir().join(format!("reforged-saves-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let s = SaveSettings::load(&d);
        assert_eq!(s, SaveSettings::default());
        assert!(s.portable);
        assert!(d.join(FILE).exists());
        std::fs::write(d.join(FILE), "folder = portable\nbackups = 3\n").unwrap();
        let s = SaveSettings::load(&d);
        assert!(s.portable);
        assert_eq!(s.backups, 3);
        assert_eq!(s.resolve(&d), d.join("saves"));
        std::fs::write(d.join(FILE), "folder = user\n").unwrap();
        assert!(!SaveSettings::load(&d).portable);
        std::fs::write(d.join(FILE), "folder = my saves # comment\n").unwrap();
        assert_eq!(SaveSettings::load(&d).resolve(&d), d.join("my saves"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn cargo_builds_keep_saves_out_of_target() {
        let d = std::env::temp_dir().join(format!("reforged-exe-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("target/release")).unwrap();
        std::fs::write(d.join("Cargo.toml"), "").unwrap();
        assert_eq!(from_exe_dir(&d.join("target/release")).unwrap(), d);
        std::fs::create_dir_all(d.join("dist")).unwrap();
        assert_eq!(from_exe_dir(&d.join("dist")).unwrap(), d.join("dist"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn old_saves_are_copied_once() {
        let d = std::env::temp_dir().join(format!("reforged-mig-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("saves/BESLES-52950SOR")).unwrap();
        std::fs::write(d.join("saves/BESLES-52950SOR/BESLES-52950SOR"), [4, 2]).unwrap();
        let to = d.join("new");
        assert!(migrate_old(&d, &to).is_some());
        assert_eq!(std::fs::read(to.join("card1/BESLES-52950SOR/BESLES-52950SOR")).unwrap(), [4, 2]);
        assert!(migrate_old(&d, &to).is_none());
        let _ = std::fs::remove_dir_all(&d);
    }
}
