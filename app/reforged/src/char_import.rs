//! F1 > Modding: "Import character model" and "Pack a mod", in the game
//! (no .bat files for players).
//!
//! An import runs `sor_extract::humanoid::import` on a background thread
//! into a new mod folder (`mods\<name>-<character>`), then loads the mods
//! again for a fresh texture replacer. The game thread picks that up with
//! [`take_ready`]: the renderer gets the new replacer, the character's F1
//! row is set to the new model and every mesh is sent again, so the model
//! shows straight away, without a restart.
//!
//! "Pack a mod" zips one mod folder into `packed-mods\<id>-<version>.zip`
//! beside the game, with an INSTALL.txt, ready to share.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use sor_gs::tex::TextureReplacer;

// ---------------------------------------------------------------------------
// Status line (shared by import and pack)

struct State {
    running: bool,
    text: String,
    generation: u64,
}

static STATE: Mutex<State> = Mutex::new(State { running: false, text: String::new(), generation: 0 });

fn set(running: bool, text: String) {
    if let Ok(mut s) = STATE.lock() {
        s.running = running;
        s.text = text;
        s.generation += 1;
    }
}

/// True while an import or a pack runs.
pub fn running() -> bool {
    STATE.lock().map(|s| s.running).unwrap_or(false)
}

/// The latest status line (empty before the first job) and a counter that
/// changes with it (to repaint the menu).
pub fn status() -> (u64, String) {
    let (g, t) = STATE.lock().map(|s| (s.generation, s.text.clone())).unwrap_or_default();
    (g + targets_generation(), t)
}

// ---------------------------------------------------------------------------
// Folders

static MODS_DIR: Mutex<Option<PathBuf>> = Mutex::new(None);

/// The mods folder the game loaded (set at start).
pub fn set_mods_dir(dir: PathBuf) {
    if let Ok(mut g) = MODS_DIR.lock() {
        *g = Some(dir);
    }
}

pub fn mods_dir() -> PathBuf {
    MODS_DIR.lock().ok().and_then(|g| g.clone()).unwrap_or_else(|| crate::display::game_folder().join("mods"))
}

/// A file or folder of a mod (`rel` is under the mods folder): from the mods
/// folder the game loaded, or, when it is not there, from the one beside the
/// exe.
pub fn mods_path(rel: &str) -> PathBuf {
    first_there(&[mods_dir(), crate::display::game_folder().join("mods")], rel)
}

/// `rel` in the first of `roots` that has it; in the first root if none has.
fn first_there(roots: &[PathBuf], rel: &str) -> PathBuf {
    roots.iter().map(|r| r.join(rel)).find(|p| p.exists()).unwrap_or_else(|| roots[0].join(rel))
}

/// Where players can drop model files (the picker starts there; without a
/// picker, the newest model there is imported).
pub fn import_dir() -> PathBuf {
    crate::display::game_folder().join("import")
}

/// Where "Pack a mod" writes its zips.
pub fn packed_dir() -> PathBuf {
    crate::display::game_folder().join("packed-mods")
}

/// Model files the importer reads.
pub fn is_model_file(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| ["glb", "gltf", "vrm"].contains(&e.to_ascii_lowercase().as_str()))
}

/// The newest model file in [`import_dir`].
pub fn newest_in_import_dir() -> Option<PathBuf> {
    let rd = std::fs::read_dir(import_dir()).ok()?;
    rd.flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file() && is_model_file(p))
        .max_by_key(|p| std::fs::metadata(p).and_then(|m| m.modified()).ok())
}

// ---------------------------------------------------------------------------
// Who a model can replace

struct Targets {
    started: bool,
    list: Vec<String>,
    generation: u64,
    error: Option<String>,
}

static TARGETS: Mutex<Targets> = Mutex::new(Targets { started: false, list: Vec::new(), generation: 0, error: None });

fn targets_generation() -> u64 {
    TARGETS.lock().map(|t| t.generation).unwrap_or(0)
}

/// What a model can be imported as: Agrippa, Octavianus, then the game's
/// enemies and NPCs with a humanoid skeleton (found in the game files on
/// a background thread the first time this is asked; until then only the
/// two players).
pub fn targets() -> Vec<String> {
    let mut out = vec!["agrippa".to_string(), "octavianus".to_string()];
    let Ok(mut t) = TARGETS.lock() else { return out };
    if !t.started {
        t.started = true;
        let game = crate::launcher::data_dir();
        let _ = std::thread::Builder::new().name("import targets".into()).spawn(move || {
            let r = sor_extract::humanoid::targets(&game);
            if let Ok(mut t) = TARGETS.lock() {
                match r {
                    Ok(l) => t.list = l,
                    Err(e) => t.error = Some(e),
                }
                t.generation += 1;
            }
        });
    }
    out.extend(t.list.iter().cloned());
    out
}

static IMPORT_TARGET: Mutex<String> = Mutex::new(String::new());
static PACK_PICK: Mutex<String> = Mutex::new(String::new());

/// F1 "Import as" (default Agrippa).
pub fn import_target() -> String {
    IMPORT_TARGET.lock().map(|t| t.clone()).ok().filter(|t| !t.is_empty()).unwrap_or_else(|| "agrippa".into())
}

pub fn set_import_target(t: String) {
    if let Ok(mut g) = IMPORT_TARGET.lock() {
        *g = t;
    }
}

/// F1 "Mod to pack" (default: the first mod, or the last import).
pub fn pack_pick() -> String {
    let cur = PACK_PICK.lock().map(|t| t.clone()).unwrap_or_default();
    let mods = packable();
    if mods.contains(&cur) {
        return cur;
    }
    mods.into_iter().next().unwrap_or_default()
}

pub fn set_pack_pick(m: String) {
    if let Ok(mut g) = PACK_PICK.lock() {
        *g = m;
    }
}

/// True once the enemy and NPC list is in.
pub fn targets_known() -> bool {
    TARGETS.lock().is_ok_and(|t| t.generation > 0)
}

/// A target's name in F1.
pub fn target_name(id: &str) -> String {
    match id {
        "agrippa" => "Agrippa".into(),
        "octavianus" => "Octavianus".into(),
        _ => format!("Enemy/NPC {id}"),
    }
}

// ---------------------------------------------------------------------------
// Import

/// A finished import for the game thread (see [`take_ready`]).
pub struct Ready {
    /// The new mod's id (= its folder).
    pub id: String,
    /// Who it replaces (`agrippa`, `octavianus`, `chNN`).
    pub character: String,
    /// The mods loaded again, new model included.
    pub replacer: Option<Box<dyn TextureReplacer>>,
}

static READY: Mutex<Option<Ready>> = Mutex::new(None);

/// A finished import, once.
pub fn take_ready() -> Option<Ready> {
    READY.lock().ok().and_then(|mut g| g.take())
}

/// A mod folder name from a file name: lower case letters, digits and
/// dashes.
fn slug(s: &str) -> String {
    let mut o = String::new();
    for c in s.chars() {
        if c.is_ascii_alphanumeric() {
            o.push(c.to_ascii_lowercase());
        } else if !o.ends_with('-') && !o.is_empty() {
            o.push('-');
        }
    }
    let o = o.trim_end_matches('-').to_string();
    if o.is_empty() {
        "model".into()
    } else {
        o.chars().take(40).collect()
    }
}

/// A folder name in `mods` not used yet: `<name>-<character>`, then -2, -3…
/// (a new name each time, so the game never shows an older import's
/// pictures from its caches).
fn free_id(mods: &Path, base: &str) -> String {
    if !mods.join(base).exists() {
        return base.to_string();
    }
    (2..).map(|n| format!("{base}-{n}")).find(|id| !mods.join(id).exists()).unwrap_or_else(|| base.to_string())
}

/// Imports `model` as `target` on a background thread, unless a job runs.
pub fn start_import(model: PathBuf, target: String) {
    if running() {
        return;
    }
    let Some(character) = sor_extract::humanoid::Character::parse(&target) else {
        set(false, format!("Can't import as {target}."));
        return;
    };
    let stem = model.file_stem().and_then(|s| s.to_str()).unwrap_or("model").to_string();
    let mods = mods_dir();
    let id = free_id(&mods, &format!("{}-{}", slug(&stem), character.id()));
    let who = target_name(&target);
    let file = model.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
    set(true, format!("Importing {file} as {who}…"));
    let game = crate::launcher::data_dir();
    let r = std::thread::Builder::new().name("character import".into()).spawn(move || {
        let opt = sor_extract::humanoid::Options { character: character.clone(), name: Some(stem.clone()), atlas: 2048 };
        let dir = mods.join(&id);
        match sor_extract::humanoid::import(&game, &model, &dir, &opt) {
            Ok(rep) if rep.meshes == 0 => {
                set(false, format!("Import failed: no model of {who} was found in the game files."));
            }
            Ok(rep) => {
                for l in &rep.log {
                    eprintln!("character import: {l}");
                }
                set(true, format!("Loading {stem}…"));
                let loaded = sor_mod::Mods::load(&mods);
                set_pack_pick(id.clone());
                if let Ok(mut g) = READY.lock() {
                    *g = Some(Ready { id: id.clone(), character: character.id().to_string(), replacer: loaded.texture_replacer() });
                }
                set(false, format!("Imported {stem} as {who} ({} outfit(s)): showing now. Switch back under Display > {}. Saved as mods\\{id}.", rep.outfits.len(), row_name(character.id())));
            }
            Err(e) => set(false, format!("Import failed: {e}")),
        }
    });
    if let Err(e) = r {
        set(false, format!("Import failed: {e}"));
    }
}

/// The Display row that switches a character's model.
fn row_name(character: &str) -> String {
    match character {
        "agrippa" => "Agrippa".into(),
        "octavianus" => "Octavianus".into(),
        c => format!("Character {c}"),
    }
}

// ---------------------------------------------------------------------------
// Pack a mod

/// The mods "Pack a mod" can choose from: folders in `mods` with a
/// mod.toml, sorted.
pub fn packable() -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(mods_dir())
        .map(|rd| rd.flatten().filter(|e| e.path().join("mod.toml").is_file()).map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| !n.starts_with('_')).collect())
        .unwrap_or_default();
    v.sort();
    v
}

/// Packs `folder` (in `mods`) on a background thread.
pub fn start_pack(folder: String) {
    if running() {
        return;
    }
    set(true, format!("Packing {folder}…"));
    let mods = mods_dir();
    let out = packed_dir();
    let r = std::thread::Builder::new().name("pack mod".into()).spawn(move || match pack(&mods, &folder, &out, &mut |done, total| {
        set(true, format!("Packing {folder}: {}%", done * 100 / total.max(1)));
    }) {
        Ok((zip, n, bytes)) => {
            set(false, format!("Packed {n} files ({:.1} MB) into {}. Nothing was uploaded.", bytes as f64 / 1e6, zip.display()));
            let _ = crate::settings_menu::open_folder(&out);
        }
        Err(e) => set(false, format!("Packing failed: {e}")),
    });
    if let Err(e) = r {
        set(false, format!("Packing failed: {e}"));
    }
}

/// A `key = "value"` line of a mod.toml.
fn toml_value(toml: &str, key: &str) -> Option<String> {
    toml.lines().find_map(|l| {
        let (k, v) = l.split_once('=')?;
        if k.trim() != key {
            return None;
        }
        let v = v.trim();
        v.strip_prefix('"').and_then(|v| v.split('"').next()).map(str::to_string)
    })
}

/// Zips `mods/<folder>` into `out/<id>-<version>.zip` (files under
/// `mods/<folder>/…` so it unzips into the game folder, plus INSTALL.txt).
/// Folders starting with `_` and preview/compare folders are left out, as
/// with tools\release\pack-mod.ps1. Returns the zip, files and bytes.
pub fn pack(mods: &Path, folder: &str, out: &Path, progress: &mut dyn FnMut(usize, usize)) -> Result<(PathBuf, usize, u64), String> {
    let src = mods.join(folder);
    let toml = std::fs::read_to_string(src.join("mod.toml")).map_err(|e| format!("mods\\{folder}\\mod.toml: {e}"))?;
    let id = toml_value(&toml, "id").unwrap_or_else(|| folder.to_string());
    let version = toml_value(&toml, "version").unwrap_or_else(|| "1.0.0".into());
    let title = toml_value(&toml, "name").unwrap_or_else(|| folder.to_string());
    let descr = toml_value(&toml, "description").unwrap_or_default();
    let mut files = Vec::new();
    walk(&src, &src, &mut files);
    files.sort();
    std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let zip_path = out.join(format!("{}-{}.zip", slug(&id), slug(&version).replace('-', ".")));
    let tmp = zip_path.with_extension("zip.part");
    let f = std::fs::File::create(&tmp).map_err(|e| format!("{}: {e}", tmp.display()))?;
    let mut z = ZipWriter::new(std::io::BufWriter::new(f));
    let install = format!(
        "{title}  (version {version})\r\n{}\r\n\r\n{descr}\r\n\r\nA mod for Shadow of Rome: Reforged (the PC recompilation). It needs the\r\ngame installed from your own disc through the Reforged launcher.\r\n\r\nInstall\r\n1. Unzip this into the folder that holds \"Shadow of Rome.exe\", so the files\r\n   end up in mods\\{folder}\\ (say Yes if Windows asks to merge folders).\r\n2. Start the game. New mods are switched on and added to\r\n   mods\\load-order.txt; later lines win over earlier ones.\r\n\r\nUninstall: delete mods\\{folder}\\, or put a - in front of its line in\r\nmods\\load-order.txt to switch it off.\r\n",
        "=".repeat(title.chars().count() + 12 + version.len())
    );
    z.add("INSTALL.txt", install.as_bytes()).map_err(|e| e.to_string())?;
    let total = files.len();
    for (i, rel) in files.iter().enumerate() {
        progress(i, total);
        let data = std::fs::read(src.join(rel)).map_err(|e| format!("{}: {e}", rel.display()))?;
        let name = format!("mods/{folder}/{}", rel.to_string_lossy().replace('\\', "/"));
        z.add(&name, &data).map_err(|e| e.to_string())?;
    }
    z.finish().map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(&zip_path);
    std::fs::rename(&tmp, &zip_path).map_err(|e| format!("{}: {e}", zip_path.display()))?;
    let bytes = std::fs::metadata(&zip_path).map(|m| m.len()).unwrap_or(0);
    Ok((zip_path, total, bytes))
}

fn walk(root: &Path, dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        let name = e.file_name().to_string_lossy().to_ascii_lowercase();
        if name.starts_with('_') || name == "previews" || name == "compare" {
            continue;
        }
        if p.is_dir() {
            walk(root, &p, out);
        } else if let Ok(rel) = p.strip_prefix(root) {
            out.push(rel.to_path_buf());
        }
    }
}

/// A plain zip writer (deflate, no zip64: up to 4 GB).
struct ZipWriter<W: Write> {
    w: W,
    at: u64,
    central: Vec<u8>,
    count: u16,
}

impl<W: Write> ZipWriter<W> {
    fn new(w: W) -> Self {
        ZipWriter { w, at: 0, central: Vec::new(), count: 0 }
    }

    fn add(&mut self, name: &str, data: &[u8]) -> std::io::Result<()> {
        let too_big = || std::io::Error::other("the mod is over 4 GB, too big for a zip; leave its biggest folders out");
        if self.count == u16::MAX {
            return Err(std::io::Error::other("more than 65535 files"));
        }
        let mut crc = flate2::Crc::new();
        crc.update(data);
        let crc = crc.sum();
        let mut enc = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
        enc.write_all(data)?;
        let packed = enc.finish()?;
        let (method, body): (u16, &[u8]) = if packed.len() < data.len() { (8, &packed) } else { (0, data) };
        let offset = u32::try_from(self.at).map_err(|_| too_big())?;
        let size = u32::try_from(data.len()).map_err(|_| too_big())?;
        let csize = body.len() as u32;
        let n = name.as_bytes();
        // Local header.
        let mut h = Vec::with_capacity(30 + n.len());
        h.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        h.extend_from_slice(&20u16.to_le_bytes()); // version needed
        h.extend_from_slice(&0x0800u16.to_le_bytes()); // UTF-8 names
        h.extend_from_slice(&method.to_le_bytes());
        h.extend_from_slice(&0u16.to_le_bytes()); // time
        h.extend_from_slice(&0x5a21u16.to_le_bytes()); // date: 2025-01-01
        h.extend_from_slice(&crc.to_le_bytes());
        h.extend_from_slice(&csize.to_le_bytes());
        h.extend_from_slice(&size.to_le_bytes());
        h.extend_from_slice(&(n.len() as u16).to_le_bytes());
        h.extend_from_slice(&0u16.to_le_bytes());
        h.extend_from_slice(n);
        self.w.write_all(&h)?;
        self.w.write_all(body)?;
        self.at += (h.len() + body.len()) as u64;
        u32::try_from(self.at).map_err(|_| too_big())?;
        // Central directory entry.
        let c = &mut self.central;
        c.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        c.extend_from_slice(&20u16.to_le_bytes()); // made by
        c.extend_from_slice(&20u16.to_le_bytes());
        c.extend_from_slice(&0x0800u16.to_le_bytes());
        c.extend_from_slice(&method.to_le_bytes());
        c.extend_from_slice(&0u16.to_le_bytes());
        c.extend_from_slice(&0x5a21u16.to_le_bytes());
        c.extend_from_slice(&crc.to_le_bytes());
        c.extend_from_slice(&csize.to_le_bytes());
        c.extend_from_slice(&size.to_le_bytes());
        c.extend_from_slice(&(n.len() as u16).to_le_bytes());
        c.extend_from_slice(&[0u8; 12]); // extra, comment, disk, attrs
        c.extend_from_slice(&offset.to_le_bytes());
        c.extend_from_slice(n);
        self.count += 1;
        Ok(())
    }

    fn finish(mut self) -> std::io::Result<()> {
        let start = u32::try_from(self.at).map_err(|_| std::io::Error::other("over 4 GB"))?;
        self.w.write_all(&self.central)?;
        let mut e = Vec::with_capacity(22);
        e.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
        e.extend_from_slice(&[0u8; 4]);
        e.extend_from_slice(&self.count.to_le_bytes());
        e.extend_from_slice(&self.count.to_le_bytes());
        e.extend_from_slice(&(self.central.len() as u32).to_le_bytes());
        e.extend_from_slice(&start.to_le_bytes());
        e.extend_from_slice(&0u16.to_le_bytes());
        self.w.write_all(&e)?;
        self.w.flush()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mod_pictures_come_from_the_loaded_mods_folder() {
        let root = std::env::temp_dir().join(format!("sor-mods-path-{}", std::process::id()));
        let (loaded, beside) = (root.join("elsewhere"), root.join("mods"));
        let rel = crate::title_screen::BACKDROP;
        for r in [&loaded, &beside] {
            std::fs::create_dir_all(r.join(rel).parent().unwrap()).unwrap();
        }
        let roots = [loaded.clone(), beside.clone()];
        assert_eq!(first_there(&roots, rel), loaded.join(rel));
        std::fs::write(beside.join(rel), b"x").unwrap();
        assert_eq!(first_there(&roots, rel), beside.join(rel));
        std::fs::write(loaded.join(rel), b"x").unwrap();
        assert_eq!(first_there(&roots, rel), loaded.join(rel));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn names_are_folder_safe() {
        assert_eq!(slug("My Cool Model (v2)"), "my-cool-model-v2");
        assert_eq!(slug("..."), "model");
    }

    #[test]
    fn a_packed_mod_unzips() {
        let root = std::env::temp_dir().join(format!("sor-pack-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let m = root.join("mods").join("test-mod");
        std::fs::create_dir_all(m.join("textures")).unwrap();
        std::fs::create_dir_all(m.join("_cache")).unwrap();
        std::fs::write(m.join("mod.toml"), "[mod]\nid = \"test-mod\"\nname = \"Test\"\nversion = \"1.2.0\"\n").unwrap();
        std::fs::write(m.join("textures").join("a.png"), vec![7u8; 5000]).unwrap();
        std::fs::write(m.join("_cache").join("skip.bin"), b"no").unwrap();
        let (zip, n, _) = pack(&root.join("mods"), "test-mod", &root.join("out"), &mut |_, _| {}).unwrap();
        assert_eq!(n, 2);
        assert!(zip.ends_with("test-mod-1.2.0.zip"), "{}", zip.display());
        if std::process::Command::new("unzip").arg("-v").output().is_ok() {
            let o = std::process::Command::new("unzip").arg("-t").arg(&zip).output().unwrap();
            let t = String::from_utf8_lossy(&o.stdout);
            assert!(o.status.success(), "{t}");
            assert!(t.contains("mods/test-mod/textures/a.png") && t.contains("INSTALL.txt") && !t.contains("skip.bin"), "{t}");
        }
        let _ = std::fs::remove_dir_all(&root);
    }
}
