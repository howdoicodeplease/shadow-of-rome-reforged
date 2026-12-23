//! Mods for Shadow of Rome: Reforged.
//!
//! A mod is a folder in `mods/` with a `mod.toml` (see [`manifest`]). It can:
//!
//! * replace any of the game's data files by asset ID ([`vfs`]): models,
//!   textures in the game's own format, stages, text, sound banks, music,
//!   voice and movies;
//! * replace textures with PNGs of any size ([`texpack`]), found with the
//!   texture dump or the export;
//! * replace models with edited glTF / glb files from the export
//!   (`models/`, same skeleton; built into game files at start, cached in
//!   `mods/_cache/models`);
//! * run a WebAssembly script before and after any game function
//!   ([`script`]), reading and changing its arguments, its result and game
//!   memory;
//! * patch game memory once at boot or every tick, with no script.
//!
//! Players choose and order mods in `mods/load-order.txt` and change their
//! settings in `mods/mods.ini`. Each start writes `mods/mods-log.txt`.
//!
//! With no mods (or `enabled = false`), nothing here touches the game: the
//! disc, the file tables and the call path are as before.
//!
//! Rust code in the engine (the native renderer, PC features) uses the same
//! call seam directly: [`sor_machine::hooks`].

#![forbid(unsafe_code)]

pub mod edges;
pub mod hidden;
pub mod moon;
pub mod ini;
pub mod manifest;
pub mod script;
pub mod texpack;
pub mod vfs;
pub mod wideart;

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use sor_machine::hooks::{Call, CallHook, HookCx, Hooks};
use sor_machine::Machine;
use sor_platform::cdvd::Disc;

use ini::{Ini, OrderEntry};
use manifest::Manifest;
use vfs::{AssetId, Catalogue, OverlayDisc};

/// Version of what mods can use (manifest, script imports). A mod whose
/// `api` is higher is not loaded.
pub const API_VERSION: u32 = 1;

/// `classTASK::manager` (0x12e230): runs every game task once per tick,
/// from `main_loop`. "Tick" patches and the scripts' tick hooks use it.
pub const TICK_FN: u32 = 0x0012_e230;

/// A mod that loaded.
#[derive(Debug, Clone)]
pub struct LoadedMod {
    pub folder: String,
    pub id: String,
    pub name: String,
    pub version: String,
    pub gameplay: bool,
    pub dir: PathBuf,
    pub manifest: Manifest,
    /// Settings: manifest defaults with the player's `mods.ini` on top.
    pub config: BTreeMap<String, String>,
}

/// Everything the mods folder asks for.
pub struct Mods {
    pub root: PathBuf,
    pub enabled: bool,
    pub settings: Ini,
    pub mods: Vec<LoadedMod>,
    /// Lines for `mods-log.txt` (and the game log).
    pub log: Vec<String>,
    /// Problems; a mod with an error is skipped, the game still starts.
    pub errors: Vec<String>,
    files: Vec<(AssetId, PathBuf, String)>,
    textures: Vec<(u64, PathBuf)>,
    /// Colour files of the upscaled texture sets (`enhanced-textures`,
    /// `remastered-textures`), by set (see [`texpack::set_of_mod`]); which
    /// one is drawn is picked at run time ([`texpack::COLOUR_SET`]).
    set_textures: Vec<(u64, PathBuf, u8)>,
    /// Look mods' textures and detailed meshes (see
    /// [`texpack::look_of_mod`]), with their look bit: drawn only while
    /// that look is on ([`texpack::LOOKS`]).
    look_textures: Vec<(u64, PathBuf, u32)>,
    /// Edited models (`models/` of each mod), later mods winning.
    models: Vec<(sor_extract::swap::Swap, String)>,
    table_writes: Vec<(u32, Vec<u8>)>,
}

fn value_str(v: &toml::Value) -> String {
    match v {
        toml::Value::String(s) => s.clone(),
        toml::Value::Integer(i) => i.to_string(),
        toml::Value::Float(f) => f.to_string(),
        toml::Value::Boolean(b) => b.to_string(),
        other => format!("{other:?}"),
    }
}

/// Resolves a function name to its retail address: the port registry's
/// mangled name (`manager__9classTASKFv`), `Class::method`, or a plain
/// symbol (`Cms_ImageRegist`).
pub fn function_addr(name: &str) -> Option<u32> {
    let all = || {
        sor_sim::gen::REGISTRY
            .iter()
            .chain(sor_sim::ports::system::PENDING)
            .chain(sor_sim::sdk::LIBRARY)
            .chain(sor_sim::ports::leaf4::part2::PENDING)
            .chain(sor_sim::ports::leaf4::dispatch::PENDING)
    };
    if let Some(p) = all().find(|p| p.name == name) {
        return Some(p.addr);
    }
    let prefix = match name.split_once("::") {
        Some((class, method)) => format!("{method}__{}{class}F", class.len()),
        None => format!("{name}__F"),
    };
    let mut hits = all()
        .filter(|p| p.name.starts_with(&prefix))
        .map(|p| p.addr);
    let first = hits.next()?;
    // An overloaded name is ambiguous: ask for the mangled one.
    hits.all(|a| a == first).then_some(first)
}

/// Every known function whose name contains `text` (for `sor-modtool find`).
pub fn find_functions(text: &str) -> Vec<(u32, &'static str)> {
    let t = match text.split_once("::") {
        Some((class, method)) => format!("{method}__{}{class}", class.len()),
        None => text.to_string(),
    }
    .to_ascii_lowercase();
    let mut v: Vec<(u32, &'static str)> = sor_sim::gen::REGISTRY
        .iter()
        .chain(sor_sim::ports::system::PENDING)
        .chain(sor_sim::sdk::LIBRARY)
        .chain(sor_sim::ports::leaf4::part2::PENDING)
        .chain(sor_sim::ports::leaf4::dispatch::PENDING)
        .filter(|p| p.name.to_ascii_lowercase().contains(&t))
        .map(|p| (p.addr, p.name))
        .collect();
    v.sort_unstable();
    v.dedup();
    v
}

impl Mods {
    /// Reads the mods folder (creating it, `mods.ini` and `load-order.txt`
    /// on first run). Never fails: problems go to [`Mods::errors`].
    pub fn load(root: &Path) -> Mods {
        let mut me = Mods {
            root: root.to_path_buf(),
            enabled: true,
            settings: Ini::default(),
            mods: Vec::new(),
            log: Vec::new(),
            errors: Vec::new(),
            files: Vec::new(),
            textures: Vec::new(),
            set_textures: Vec::new(),
            look_textures: Vec::new(),
            models: Vec::new(),
            table_writes: Vec::new(),
        };
        if let Err(e) = std::fs::create_dir_all(root) {
            me.errors.push(format!("{}: {e}", root.display()));
            me.enabled = false;
            return me;
        }
        let ini_path = root.join("mods.ini");
        let mut ini_text = std::fs::read_to_string(&ini_path).unwrap_or_default();
        if ini_text.trim().is_empty() {
            ini_text = ini::INI_HEADER.to_string();
            let _ = std::fs::write(&ini_path, &ini_text);
        }
        me.settings = Ini::parse(&ini_text);
        me.enabled = me.settings.flag("", "enabled", true);

        // Load order: the file's order, then any new folders (by name).
        let order_path = root.join("load-order.txt");
        let mut order = ini::parse_order(&std::fs::read_to_string(&order_path).unwrap_or_default());
        let mut folders: Vec<String> = std::fs::read_dir(root)
            .map(|rd| {
                rd.flatten()
                    .filter(|e| e.path().join("mod.toml").is_file())
                    .map(|e| e.file_name().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default();
        folders.sort();
        let before = order.clone();
        order.retain(|e| folders.contains(&e.folder));
        for f in folders {
            if !order.iter().any(|e| e.folder == f) {
                order.push(OrderEntry {
                    folder: f,
                    enabled: true,
                });
            }
        }
        if order != before || !order_path.exists() {
            let _ = ini::write_order(&order_path, &order);
        }

        if !me.enabled {
            me.log
                .push("mods: turned off in mods.ini (enabled = false)".into());
            return me;
        }
        let mut new_sections = String::new();
        for e in order.iter().filter(|e| e.enabled) {
            match me.load_one(root, &e.folder) {
                Ok(m) => {
                    if !me.settings.sections.contains_key(&m.id) && !m.manifest.config.is_empty() {
                        new_sections.push_str(&format!("\n[{}]\n", m.id));
                        for (k, v) in &m.manifest.config {
                            new_sections.push_str(&format!("{k} = {}\n", value_str(v)));
                        }
                    }
                    me.mods.push(m);
                }
                Err(err) => me.errors.push(format!("{}: {err} (skipped)", e.folder)),
            }
        }
        if !new_sections.is_empty() {
            // Show each mod's settings to the player, with its defaults.
            let _ = std::fs::write(
                &ini_path,
                format!(
                    "{}{new_sections}",
                    ini_text.trim_end_matches('\n').to_string() + "\n"
                ),
            );
        }
        let off: Vec<&str> = order
            .iter()
            .filter(|e| !e.enabled)
            .map(|e| e.folder.as_str())
            .collect();
        if !off.is_empty() {
            me.log
                .push(format!("mods: off in load-order.txt: {}", off.join(", ")));
        }
        me.collect_assets();
        me
    }

    fn load_one(&mut self, root: &Path, folder: &str) -> Result<LoadedMod, String> {
        let dir = root.join(folder);
        let text =
            std::fs::read_to_string(dir.join("mod.toml")).map_err(|e| format!("mod.toml: {e}"))?;
        let manifest = manifest::parse(&text).map_err(|e| format!("mod.toml: {e}"))?;
        if let Some(api) = manifest.info.api {
            if api > API_VERSION {
                return Err(format!(
                    "needs mod API {api}; this build has {API_VERSION} (update the game)"
                ));
            }
        }
        let ids = manifest.info.texture_ids.unwrap_or(1);
        if ids != sor_gs::tex::TEXTURE_ID_VERSION {
            return Err(format!(
                "made for texture ids v{ids}; this build uses v{} (get the mod's version for this game build)",
                sor_gs::tex::TEXTURE_ID_VERSION
            ));
        }
        let id = manifest
            .info
            .id
            .clone()
            .unwrap_or_else(|| folder.to_string());
        if self.mods.iter().any(|m| m.id == id) {
            return Err(format!("a mod with id `{id}` is already loaded"));
        }
        let mut config: BTreeMap<String, String> = manifest
            .config
            .iter()
            .map(|(k, v)| (k.clone(), value_str(v)))
            .collect();
        if let Some(s) = self.settings.sections.get(&id) {
            for (k, v) in s {
                config.insert(k.clone(), v.clone());
            }
        }
        Ok(LoadedMod {
            folder: folder.to_string(),
            name: manifest.info.name.clone().unwrap_or_else(|| id.clone()),
            version: manifest.info.version.clone().unwrap_or_else(|| "?".into()),
            gameplay: manifest.info.gameplay || !manifest.patches.is_empty(),
            id,
            dir,
            manifest,
            config,
        })
    }

    /// Replacement files and textures of all mods, later mods winning.
    fn collect_assets(&mut self) {
        let mut files: BTreeMap<AssetId, (PathBuf, String)> = BTreeMap::new();
        let mut tex: HashMap<u64, (PathBuf, String)> = HashMap::new();
        let mut sets: Vec<(u64, PathBuf, u8)> = Vec::new();
        let mut looks: Vec<(u64, PathBuf, u32)> = Vec::new();
        for m in &self.mods {
            let mut mine = vfs::scan_files(&m.dir.join("files"));
            for (k, v) in &m.manifest.files {
                match AssetId::parse(k) {
                    Some(id) => mine.push((id, m.dir.join(v))),
                    None => self.errors.push(format!(
                        "{}: [files] `{k}`: not an asset ID such as IMAGE0/123",
                        m.id
                    )),
                }
            }
            for (id, p) in mine {
                if let Some((_, other)) = files.insert(id, (p, m.id.clone())) {
                    if other != m.id {
                        self.log
                            .push(format!("mods: {id}: {} replaces {other}'s copy", m.id));
                    }
                }
            }
            let mut t = Vec::new();
            texpack::scan(&m.dir.join("textures"), &mut t);
            if let Some(set) = texpack::set_of_mod(&m.id) {
                // An upscaled set: its colours are kept apart and chosen in
                // the settings; its maps and meshes join the others.
                let (colour, rest): (Vec<_>, Vec<_>) = t.into_iter().partition(|(_, p)| texpack::is_colour(p));
                sets.extend(colour.into_iter().map(|(id, p)| (id, p, set)));
                t = rest;
            }
            let imported = m.manifest.look.as_ref().and_then(|l| {
                let name = m.manifest.info.name.clone().unwrap_or_else(|| m.id.clone());
                texpack::register_look(&m.id, &name, &l.character)
            });
            if let Some(look) = imported.or_else(|| texpack::look_of_mod(&m.id)) {
                // A character look: everything it brings is kept apart and
                // drawn only while the look is on in the settings.
                looks.extend(t.drain(..).map(|(id, p)| (id, p, look)));
            }
            for (id, p) in t {
                if let Some((_, other)) = tex.insert(id, (p, m.id.clone())) {
                    if other != m.id {
                        self.log.push(format!(
                            "mods: texture {id:016x}: {} replaces {other}'s",
                            m.id
                        ));
                    }
                }
            }
        }
        let mut models: BTreeMap<String, (sor_extract::swap::Swap, String)> = BTreeMap::new();
        for m in &self.mods {
            for sw in sor_extract::swap::find(&m.dir.join("models")) {
                if let Some((_, other)) = models.insert(sw.model.clone(), (sw.clone(), m.id.clone())) {
                    if other != m.id {
                        self.log.push(format!("mods: model {}: {} replaces {other}'s", sw.model, m.id));
                    }
                }
            }
        }
        self.models = models.into_values().collect();
        self.files = files.into_iter().map(|(id, (p, m))| (id, p, m)).collect();
        let mut t: Vec<(u64, PathBuf)> = tex.into_iter().map(|(id, (p, _))| (id, p)).collect();
        t.sort();
        self.textures = t;
        self.set_textures = sets;
        self.look_textures = looks;
    }

    /// Mods that change gameplay (for the log, replays and snapshots).
    pub fn gameplay_mods(&self) -> Vec<&str> {
        self.mods
            .iter()
            .filter(|m| m.gameplay)
            .map(|m| m.id.as_str())
            .collect()
    }

    /// Builds the game files for the mods' edited models (or takes them from
    /// the cache) and adds them to the replaced files.
    fn build_models(&mut self, disc: &mut dyn Disc, cat: &Catalogue, names: &[String]) {
        let count = vfs::BANKS[0].count;
        let replaced: HashMap<u16, PathBuf> =
            self.files.iter().filter(|f| f.0.bank == 0).map(|f| (f.0.index, f.1.clone())).collect();
        // Cache key: the glTF files and everything beside them (buffers),
        // the replaced files, and where the game's files are.
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mut mix = |b: &[u8]| {
            for &x in b {
                h = (h ^ u64::from(x)).wrapping_mul(0x100_0000_01b3);
            }
            h = h.rotate_left(5) ^ b.len() as u64;
        };
        mix(b"models-v1");
        let stamp = |p: &Path| {
            std::fs::metadata(p)
                .map(|m| format!("{}:{}:{:?}", p.display(), m.len(), m.modified().ok()))
                .unwrap_or_default()
        };
        for (sw, _) in &self.models {
            mix(sw.model.as_bytes());
            if let Some(dir) = sw.gltf.parent() {
                let mut ents: Vec<PathBuf> =
                    std::fs::read_dir(dir).map(|r| r.flatten().map(|e| e.path()).collect()).unwrap_or_default();
                ents.sort();
                for e in ents {
                    mix(stamp(&e).as_bytes());
                }
            }
        }
        for (i, p) in &replaced {
            mix(&i.to_le_bytes());
            mix(stamp(p).as_bytes());
        }
        for i in 0..count {
            let (l, n) = cat.locate(AssetId { bank: 0, index: i }).unwrap_or_default();
            mix(&l.to_le_bytes());
            mix(&n.to_le_bytes());
        }
        let dir = self.root.join("_cache").join("models").join(format!("{h:016x}"));
        let done = dir.join("done.txt");
        let built: Vec<(u16, PathBuf)> = if let Ok(text) = std::fs::read_to_string(&done) {
            self.log.push(format!("mods: models: built files from the cache ({})", dir.display()));
            for l in text.lines().filter(|l| l.starts_with("log ")) {
                self.log.push(l[4..].to_string());
            }
            text.lines()
                .filter_map(|l| l.strip_prefix("file "))
                .filter_map(|n| n.parse::<u16>().ok())
                .map(|n| (n, dir.join("IMAGE0").join(format!("{n:04}.bin"))))
                .collect()
        } else {
            let t0 = std::time::Instant::now();
            let swaps: Vec<sor_extract::swap::Swap> = self.models.iter().map(|m| m.0.clone()).collect();
            let files: Vec<usize> = (0..usize::from(count)).collect();
            let mut read = |n: usize| -> Option<Vec<u8>> {
                match replaced.get(&(n as u16)) {
                    Some(p) => std::fs::read(p).ok(),
                    None => vfs::read_original(disc, cat, AssetId { bank: 0, index: n as u16 }),
                }
            };
            let o = sor_extract::swap::build(names, &files, &mut read, &swaps, &mut |_, _| {});
            for e in &o.errors {
                self.errors.push(format!("models: {e}"));
            }
            self.log.extend(o.log.iter().cloned());
            let _ = std::fs::create_dir_all(dir.join("IMAGE0"));
            let mut list = Vec::new();
            let mut ok = true;
            for b in &o.built {
                let p = dir.join("IMAGE0").join(format!("{:04}.bin", b.file));
                if let Err(e) = std::fs::write(&p, &b.bytes) {
                    self.errors.push(format!("models: {}: {e}", p.display()));
                    ok = false;
                    continue;
                }
                list.push((b.file as u16, p));
            }
            self.log.push(format!(
                "mods: models: {} edited model(s) built into {} game file(s) in {:.1} s",
                swaps.len(),
                list.len(),
                t0.elapsed().as_secs_f64()
            ));
            // Only a clean build is reused; errors are shown again next start.
            if ok && o.errors.is_empty() {
                let mut text = String::new();
                for l in &o.log {
                    text.push_str(&format!("log {l}\n"));
                }
                for (n, _) in &list {
                    text.push_str(&format!("file {n}\n"));
                }
                let _ = std::fs::write(&done, text);
                // Older builds are of no use any more.
                if let (Some(parent), Some(mine)) = (dir.parent(), dir.file_name()) {
                    for e in std::fs::read_dir(parent).into_iter().flatten().flatten() {
                        if e.file_name() != mine && e.path().join("done.txt").is_file() {
                            let _ = std::fs::remove_dir_all(e.path());
                        }
                    }
                }
            }
            list
        };
        for (n, p) in built {
            let id = AssetId { bank: 0, index: n };
            self.files.retain(|f| f.0 != id);
            self.files.push((id, p, "models".into()));
        }
        self.files.sort_by(|a, b| a.0.cmp(&b.0));
    }

    /// Wraps the player's disc so replaced files are found. Call before
    /// `Boot::new`; [`Mods::install`] then points the game at them.
    /// True when mods replace game files or models (the disc the game
    /// reads then differs from the installed one).
    pub fn replaces_files(&self) -> bool {
        !self.files.is_empty() || !self.models.is_empty()
    }

    pub fn prepare_disc(&mut self, disc: Box<dyn Disc + Send>) -> Box<dyn Disc + Send> {
        self.prepare_disc_with_elf(disc, None)
    }

    /// [`Mods::prepare_disc`] with the executable given (tools that boot
    /// from a partial image); `None` reads it from the disc.
    pub fn prepare_disc_with_elf(
        &mut self,
        mut disc: Box<dyn Disc + Send>,
        elf: Option<&[u8]>,
    ) -> Box<dyn Disc + Send> {
        if self.files.is_empty() && self.models.is_empty() {
            return disc;
        }
        // The file tables live in the executable: read them from the disc.
        let mut elf_owned: Option<Vec<u8>> = None;
        let cat = (|| -> Result<Catalogue, String> {
            let elf = match elf {
                Some(e) => e,
                None => {
                    let path =
                        sor_machine::disc::boot_path(&mut *disc).ok_or("no BOOT2 in SYSTEM.CNF")?;
                    elf_owned = Some(sor_machine::disc::read_file(&mut *disc, &path)
                        .ok_or("boot file not on the disc")?);
                    elf_owned.as_deref().unwrap_or_default()
                }
            };
            let mut ram = sor_machine::Ram::new();
            sor_machine::mem::load_elf(&mut ram, elf)?;
            Catalogue::read(&mut *disc, &mut ram)
        })();
        let cat = match cat {
            Ok(c) => c,
            Err(e) => {
                self.errors.push(format!("file replacement off: {e}"));
                return disc;
            }
        };
        if !self.models.is_empty() {
            let elf_bytes: Option<&[u8]> = elf.or(elf_owned.as_deref());
            let names = elf_bytes.map(sor_extract::pack::file_names).unwrap_or_default();
            self.build_models(&mut *disc, &cat, &names);
            if self.files.is_empty() {
                return disc;
            }
        }
        let list: Vec<(AssetId, PathBuf)> =
            self.files.iter().map(|(i, p, _)| (*i, p.clone())).collect();
        match OverlayDisc::new(disc, list, &cat) {
            Ok((od, writes)) => {
                for (e, (_, _, m)) in od.extents().iter().zip(&self.files) {
                    let (_, orig) = cat.locate(e.id).unwrap_or_default();
                    self.log.push(format!(
                        "mods: {} from {m} ({} bytes, was {} sectors) <- {}",
                        e.id,
                        e.bytes,
                        orig,
                        e.path.display()
                    ));
                }
                self.table_writes = writes;
                Box::new(od)
            }
            Err((disc, e)) => {
                self.errors.push(format!("file replacement off: {e}"));
                disc
            }
        }
    }

    /// Points the game at replaced files, applies boot patches and installs
    /// script and tick-patch hooks. Call once after `Boot::new`, before the
    /// first frame.
    pub fn install(&mut self, m: &mut Machine) {
        for (addr, bytes) in &self.table_writes {
            for (i, b) in bytes.iter().enumerate() {
                m.ram.wr(addr + i as u32, *b);
            }
        }
        let trace = self.settings.flag("", "trace_hooks", false);
        let mut hooks: Vec<Box<dyn CallHook>> = Vec::new();
        let mut tick_patches: Vec<(String, u32, Vec<u8>)> = Vec::new();
        let mods = self.mods.clone();
        for md in &mods {
            for p in &md.manifest.patches {
                let (data, tick) = match (p.data(), p.every_tick()) {
                    (Ok(d), Ok(t)) => (d, t),
                    (Err(e), _) | (_, Err(e)) => {
                        self.errors.push(format!("{}: {e}", md.id));
                        continue;
                    }
                };
                if tick {
                    tick_patches.push((md.id.clone(), p.addr, data));
                } else {
                    for (i, b) in data.iter().enumerate() {
                        m.ram.wr(p.addr + i as u32, *b);
                    }
                    self.log.push(format!(
                        "mods: {}: patched {} bytes at {:#x}",
                        md.id,
                        data.len(),
                        p.addr
                    ));
                }
            }
            let Some(sc) = &md.manifest.script else {
                if !md.manifest.hooks.is_empty() {
                    self.errors
                        .push(format!("{}: [[hook]] needs a [script]", md.id));
                }
                continue;
            };
            let mut decl = Vec::new();
            let mut bad = false;
            for h in &md.manifest.hooks {
                let addr = match (h.addr, &h.function) {
                    (Some(a), _) => Some(a),
                    (None, Some(f)) => function_addr(f),
                    (None, None) => None,
                };
                match addr {
                    Some(a) => decl.push((a, h.before.clone(), h.after.clone())),
                    None => {
                        self.errors.push(format!(
                            "{}: hook `{}`: unknown function (try sor-modtool find)",
                            md.id,
                            h.function.as_deref().unwrap_or("?")
                        ));
                        bad = true;
                    }
                }
            }
            if bad {
                continue;
            }
            let path = md.dir.join(&sc.wasm);
            let loaded = std::fs::read(&path)
                .map_err(|e| format!("{}: {e}", path.display()))
                .and_then(|w| script::Script::load(&md.id, &w, md.config.clone(), &decl, sc.fuel));
            match loaded {
                Ok(mut s) => {
                    s.trace = trace;
                    self.log.push(format!(
                        "mods: {}: script {} with {} hooks",
                        md.id,
                        sc.wasm,
                        s.hook_count()
                    ));
                    hooks.push(Box::new(s));
                }
                Err(e) => self
                    .errors
                    .push(format!("{}: script: {e} (skipped)", md.id)),
            }
        }
        if !tick_patches.is_empty() {
            self.log.push(format!(
                "mods: {} memory patches every tick",
                tick_patches.len()
            ));
            hooks.insert(0, Box::new(TickPatches(tick_patches)));
        }
        if hooks.is_empty() {
            return;
        }
        let set = m.hooks.get_or_insert_with(|| Box::new(Hooks::new()));
        for h in hooks {
            set.add(h);
        }
    }

    /// The texture packs (and the dump when `dump_textures = true`), for the
    /// renderer. `None` when there is nothing to do.
    pub fn texture_replacer(&self) -> Option<Box<dyn sor_gs::tex::TextureReplacer>> {
        let dump = (self.enabled && self.settings.flag("", "dump_textures", false))
            .then(|| self.root.join("_dump").join("textures"));
        let packs = texpack::TexturePacks::new(self.textures.clone(), dump)
            .with_sets(self.set_textures.clone())
            .with_looks(self.look_textures.clone());
        (!packs.is_empty()).then(|| Box::new(packs) as Box<dyn sor_gs::tex::TextureReplacer>)
    }

    /// `wide_art` in `mods.ini` (default on): 16:9 versions of the game's
    /// 4:3 full-screen pictures, from the mods' packs and the `wide-art`
    /// folder. Off: those screens stay 4:3 with side bars.
    pub fn wide_art_on(&self) -> bool {
        self.settings.flag("", "wide_art", true)
    }

    /// Each loaded mod's `wide-art` folder, in load order (later wins), for
    /// [`wideart::WideArtDir::with_packs`]. Empty when `wide_art = false`.
    pub fn wide_art_dirs(&self) -> Vec<PathBuf> {
        if !self.wide_art_on() {
            return Vec::new();
        }
        self.mods
            .iter()
            .map(|m| m.dir.join("wide-art"))
            .filter(|d| d.is_dir())
            .collect()
    }

    /// A summary for the game log and `mods-log.txt`.
    pub fn report(&self) -> String {
        let mut s = String::new();
        if self.mods.is_empty() && self.errors.is_empty() {
            s.push_str("mods: none loaded\n");
        }
        for m in &self.mods {
            s.push_str(&format!(
                "mods: loaded {} {} ({}){}\n",
                m.name,
                m.version,
                m.id,
                if m.gameplay {
                    " [changes gameplay]"
                } else {
                    ""
                }
            ));
        }
        if !self.textures.is_empty() {
            s.push_str(&format!(
                "mods: {} replacement textures\n",
                self.textures.len()
            ));
        }
        if self.settings.flag("", "dump_textures", false) {
            s.push_str("mods: dumping textures to mods/_dump/textures\n");
        }
        if !self.wide_art_on() {
            s.push_str("mods: 16:9 pictures off (wide_art = false)\n");
        } else {
            for d in self.wide_art_dirs() {
                s.push_str(&format!("mods: 16:9 pictures from {}\n", d.display()));
            }
        }
        for l in &self.log {
            s.push_str(l);
            s.push('\n');
        }
        let gp = self.gameplay_mods();
        if !gp.is_empty() {
            s.push_str(&format!("mods: GAMEPLAY CHANGED by {}\n", gp.join(", ")));
        }
        for e in &self.errors {
            s.push_str(&format!("mods: ERROR {e}\n"));
        }
        s
    }

    pub fn write_report(&self) {
        let _ = std::fs::write(self.root.join("mods-log.txt"), self.report());
    }
}

/// Memory patches written before every tick.
struct TickPatches(Vec<(String, u32, Vec<u8>)>);

impl CallHook for TickPatches {
    fn name(&self) -> &str {
        "tick patches"
    }
    fn addrs(&self) -> Vec<u32> {
        vec![TICK_FN]
    }
    fn before(&mut self, cx: &mut HookCx<'_>, _call: &mut Call) {
        let g = cx.guest();
        for (_, addr, data) in &self.0 {
            for (i, b) in data.iter().enumerate() {
                g.write_u8(addr + i as u32, *b);
            }
        }
    }
}
