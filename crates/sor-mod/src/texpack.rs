//! Texture packs and the texture dump.
//!
//! Every texture the game draws has an id: a hash of its decoded texels
//! (palette applied), `sor_gs::tex::content_hash`. The dump writes each one
//! once as `mods/_dump/textures/<id>.png`; a pack is any folder of PNGs
//! named `<id>.png` (16 hex digits, anything after them ignored, so
//! `1a2b3c4d5e6f7a8b_gate.png` works) under a mod's `textures/`, in any
//! sub-folders. A replacement may be any size: 2x or 4x the original adds
//! detail. PS2 alpha runs 0-128 (0x80 opaque); PNGs use the usual 0-255,
//! and both directions are converted.

use std::collections::{HashMap, HashSet};
use std::io::BufWriter;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Sender};
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicU8, Ordering::Relaxed};
use std::sync::Arc;

use sor_gs::tex::{MaterialMap, Replacement, Texture, TextureReplacer};

/// Upscaled texture sets the settings choose between (F1 > Display >
/// Textures, display.ini `textures`): the game's own colour, the first
/// upscale (`mods/enhanced-textures`, Real-ESRGAN) or the remastered one
/// (`mods/remastered-textures`, a model trained on game textures).
pub const SET_ORIGINAL: u8 = 0;
pub const SET_ENHANCED: u8 = 1;
pub const SET_REMASTERED: u8 = 2;
/// Names for display.ini, by set.
pub const SET_NAMES: [&str; 3] = ["original", "enhanced", "remastered"];

/// The set drawn now. A texture missing from the chosen set falls back to
/// the next lower one (remastered -> enhanced -> the game's own), and one
/// the enhanced set lacks takes the remastered file if it is a model's (it
/// has material maps): the enhanced set never had the game's 149 weapon,
/// shield and armour textures, which are tiny and dithered (64-128 texels)
/// and showed as a chequered pattern beside everything else upscaled.
/// Other mods' colour files always win over the sets.
pub static COLOUR_SET: AtomicU8 = AtomicU8::new(SET_REMASTERED);

/// The set a mod's `textures/` folder belongs to, by mod id.
pub fn set_of_mod(id: &str) -> Option<u8> {
    match id {
        "enhanced-textures" => Some(SET_ENHANCED),
        "remastered-textures" => Some(SET_REMASTERED),
        _ => None,
    }
}

/// Texture edge repair (F1 > Display > World > "Texture edges",
/// display.ini `texture_edges`): true = pack material maps get no ridge
/// along their borders and upscaled colours meet their neighbours like the
/// game's own ([`crate::edges`]); false = the pack files as they are.
pub static EDGE_FIX: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// Cache-id salt of a colour replacement with its edges repaired, so
/// switching [`EDGE_FIX`] never draws a stale GPU copy.
const EDGE_SALT: u64 = 0x6564_6765_5f66_6978;

/// Character looks turned on now (bits): a look mod's textures and
/// detailed meshes are drawn only while its bit is set (F1 > Display).
pub static LOOKS: AtomicU32 = AtomicU32::new(0);

/// Pack loading (F1 > Graphics > "Texture pack loading", display.ini
/// `pack_loading`): true = in the background (a texture is drawn as the
/// game's own until its pack files are read, a moment later; the game
/// never waits), false = the draw waits for the files (the old way: an
/// area's first frame could hold the game up for seconds).
pub static BACKGROUND: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Replacements the background readers are reading now, in every
/// texture-pack set ([`reading`]): counted up when asked, down when read.
static READING: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// How many replacements the background readers ([`BACKGROUND`]) are
/// still reading for the renderer (a load warm-up waits for them).
pub fn reading() -> usize {
    READING.load(Relaxed)
}

/// Threads reading pack files in the background: a few at once keeps a
/// hard disk from seeking between many files and still uses the CPU.
const LOADERS: usize = 3;

/// What one replacement needs read: everything [`TexturePacks::build`]
/// looks up, so a loader thread can read it with no access to the packs.
struct Plan {
    id: u64,
    colour: Option<(PathBuf, usize)>,
    extra: Option<Vec<PathBuf>>,
    /// For maps only, or an upscaled set's colour: the game's own colour.
    game: (u32, u32, Vec<u32>),
    /// [`EDGE_FIX`] when planned.
    edges: bool,
    /// A look's colour (`look_replace`): the look's bit; 0 = a pack's.
    look: u32,
}

impl Plan {
    fn run(&self, parallel: bool) -> Option<Arc<Replacement>> {
        match &self.colour {
            Some((path, set)) => match load_files(Some(path), self.extra.as_ref(), parallel) {
                (Some(Ok((mut w, mut h, mut texels))), mut maps) if w > 0 && h > 0 => {
                    // Sets 3.. are looks (3 + look bit index): each its own salt, so
                    // two looks of one texture never share a GPU copy.
                    let mut id = self.id ^ if *set >= 3 { LOOK_SALT.rotate_left(*set as u32) } else { SET_SALT[*set] };
                    if matches!(*set, 1 | 2) {
                        let (ow, oh, ref orig) = self.game;
                        crate::hidden::restore(&mut texels, w as usize, h as usize, orig, ow as usize, oh as usize, &mut maps);
                    }
                    if self.edges {
                        crate::edges::fix_maps(&mut maps);
                        if matches!(*set, 1 | 2) && self.game.0 > 0 {
                            let (ow, oh, ref orig) = self.game;
                            crate::edges::anchor_colour_edges(&mut texels, w as usize, h as usize, orig, ow as usize, oh as usize);
                            let (sky, game) = ((w as usize, h as usize, &texels[..]), (ow as usize, oh as usize, &orig[..]));
                            if let Some(sky) = crate::moon::repair(self.id, sky, game) {
                                (w, h, texels) = sky;
                            }
                        }
                        id ^= EDGE_SALT;
                    }
                    maps.iter_mut().for_each(MaterialMap::compact);
                    Some(Arc::new(Replacement { id, width: w, height: h, texels, maps }))
                }
                (Some(Err(e)), _) => {
                    eprintln!("mods: texture {}: {e}", path.display());
                    None
                }
                _ => None,
            },
            // Maps only: the game's own colour, with the pack's maps. Same
            // id as the original (same texels), so renderers share its GPU
            // copy and draw it exactly as before; only the maps are new.
            None => {
                let (_, mut maps) = load_files(None, self.extra.as_ref(), parallel);
                if self.edges {
                    crate::edges::fix_maps(&mut maps);
                }
                maps.iter_mut().for_each(MaterialMap::compact);
                (!maps.is_empty()).then(|| {
                    Arc::new(Replacement { id: self.id, width: self.game.0, height: self.game.1, texels: self.game.2.clone(), maps })
                })
            }
        }
    }
}

/// The background loader threads: plans in, replacements out (with the
/// choice generation they were asked under).
struct Loader {
    tx: Sender<(u64, Plan)>,
    /// (generation, texture id, look bit or 0, replacement).
    rx: std::sync::Mutex<std::sync::mpsc::Receiver<(u64, u64, u32, Option<Arc<Replacement>>)>>,
    asked: HashSet<u64>,
    /// Looks' colours being read, by (texture id, look bit).
    look_asked: HashSet<(u64, u32)>,
    gen: u64,
}

impl Loader {
    fn new() -> Option<Loader> {
        let (tx, jobs) = channel::<(u64, Plan)>();
        let (done_tx, rx) = channel();
        let jobs = Arc::new(std::sync::Mutex::new(jobs));
        for i in 0..LOADERS {
            let jobs = Arc::clone(&jobs);
            let done = done_tx.clone();
            std::thread::Builder::new()
                .name(format!("texture packs {i}"))
                .spawn(move || loop {
                    let job = jobs.lock().unwrap_or_else(|e| e.into_inner()).recv();
                    let Ok((gen, plan)) = job else { break };
                    let r = plan.run(false);
                    READING.fetch_sub(1, Relaxed);
                    if done.send((gen, plan.id, plan.look, r)).is_err() {
                        break;
                    }
                })
                .ok()?;
        }
        Some(Loader { tx, rx: std::sync::Mutex::new(rx), asked: HashSet::new(), look_asked: HashSet::new(), gen: 0 })
    }
}
/// Female Octavianus (mod `octavianus-female`).
pub const LOOK_OCTAVIANUS_FEMALE: u32 = 1;

/// A character model imported with `sor-extract --character` (a mod with a
/// `[look]` table): drawn in place of that character while its bit is on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedLook {
    /// The mod's id (display.ini keeps this).
    pub id: String,
    /// The mod's name, shown in F1.
    pub name: String,
    /// `agrippa` or `octavianus`.
    pub character: String,
    /// Its bit in [`LOOKS`].
    pub bit: u32,
}

/// Imported looks found by the mod loader, by bit (2, 4, 8, ..; bit 1 is
/// the female Octavianus).
static IMPORTED: std::sync::Mutex<Vec<ImportedLook>> = std::sync::Mutex::new(Vec::new());

/// Gives the imported look of mod `id` its bit (the same one again if it
/// already has one); None once all 31 are taken.
pub fn register_look(id: &str, name: &str, character: &str) -> Option<u32> {
    let mut v = IMPORTED.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(l) = v.iter().find(|l| l.id == id) {
        return Some(l.bit);
    }
    let used: u32 = v.iter().fold(LOOK_OCTAVIANUS_FEMALE, |a, l| a | l.bit);
    let bit = (0..32).map(|i| 1u32 << i).find(|b| used & b == 0)?;
    v.push(ImportedLook { id: id.to_string(), name: name.to_string(), character: character.to_ascii_lowercase(), bit });
    Some(bit)
}

/// The imported looks, in load order.
pub fn imported_looks() -> Vec<ImportedLook> {
    IMPORTED.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// The look a mod belongs to, by mod id (see [`LOOKS`]).
pub fn look_of_mod(id: &str) -> Option<u32> {
    match id {
        "octavianus-female" => Some(LOOK_OCTAVIANUS_FEMALE),
        _ => IMPORTED.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|l| l.id == id).map(|l| l.bit),
    }
}

/// Cache-id salt of a look's colours, by look bit index.
const LOOK_SALT: u64 = 0x6c6f_6f6b_5f74_6578; // "look_tex"

/// A colour file (not a material map or a detailed mesh), as [`scan`] lists.
pub fn is_colour(p: &Path) -> bool {
    !is_mesh(p) && map_kind(p).is_none()
}

/// Cache-id salt of a replacement by set (0 = another mod's colour), so
/// switching sets never draws a stale GPU copy.
const SET_SALT: [u64; 3] = [0x6d6f_645f_7465_7821, 0x656e_685f_7465_7821, 0x7265_6d5f_7465_7821];

/// Material map suffixes a pack may add to a texture's file name.
/// `albedo` is the colour with the painted-in light taken out and `sss`
/// the subsurface amount (both written by `sor-matgen`); renderers that
/// don't use a kind ignore it, but every kind must be listed here so its
/// file is never mistaken for the colour (`<id>_albedo.png` starts with
/// the id too).
pub const MAP_KINDS: [&str; 7] = ["normal", "roughness", "metal", "ao", "height", "albedo", "sss"];

/// The material map a file is, from the end of its name (`..._normal.png`).
pub fn map_kind(path: &Path) -> Option<&'static str> {
    let stem = path.file_stem()?.to_string_lossy().to_ascii_lowercase();
    MAP_KINDS
        .into_iter()
        .find(|k| stem.len() > 16 && stem.ends_with(&format!("_{k}")))
}

/// Id of a pack file from its name, if it starts with 16 hex digits.
pub fn id_of(name: &str) -> Option<u64> {
    let hex: String = name.chars().take(16).collect();
    if hex.len() == 16 && hex.chars().all(|c| c.is_ascii_hexdigit()) {
        u64::from_str_radix(&hex, 16).ok()
    } else {
        None
    }
}

/// All `<id>*.png` files under `dir`. For a mod's `textures` folder, also
/// the detailed meshes beside it (`hd-meshes/<hash>.mesh`, see
/// `sor_native::hdmesh`; [`TexturePacks::new`] files them apart).
pub fn scan(dir: &Path, out: &mut Vec<(u64, PathBuf)>) {
    if dir.file_name().is_some_and(|n| n.eq_ignore_ascii_case("textures")) {
        if let Some(rd) = dir.parent().and_then(|m| std::fs::read_dir(m.join("hd-meshes")).ok()) {
            let mut v: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| is_mesh(p)).collect();
            v.sort();
            for p in v {
                if let Some(id) = p.file_name().and_then(|n| id_of(&n.to_string_lossy())) {
                    out.push((mesh_key(id), p));
                }
            }
        }
    }
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    // The listing's own file types and names: asking the file system
    // about each of tens of thousands of pack files again (is it a
    // folder? is the colour beside this map there?) took seconds at every
    // start on Windows.
    let mut v: Vec<(PathBuf, bool)> = rd
        .flatten()
        .map(|e| {
            let p = e.path();
            let is_dir = match e.file_type() {
                Ok(t) if t.is_symlink() => p.is_dir(),
                Ok(t) => t.is_dir(),
                Err(_) => p.is_dir(),
            };
            (p, is_dir)
        })
        .collect();
    v.sort();
    let files: HashSet<String> = v
        .iter()
        .filter(|(_, d)| !d)
        .filter_map(|(p, _)| p.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()))
        .collect();
    for (p, is_dir) in v {
        if is_dir {
            scan(&p, out);
        } else if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("png")) {
            if let Some(id) = p.file_name().and_then(|n| id_of(&n.to_string_lossy())) {
                match map_kind(&p) {
                    None => out.push((id, p)),
                    // A map with no colour file beside it belongs to a
                    // maps-only pack (sor-matgen's): it is listed too and
                    // [`TexturePacks::new`] files it under its id.
                    Some(kind) if !has_colour(&files, &p, kind) => out.push((map_key(id, kind), p)),
                    Some(_) => {}
                }
            }
        }
    }
}

/// Whether the colour file of the map `p` (`colour_of_map`) is among the
/// folder's `files` (lower-case names; Windows names ignore case).
fn has_colour(files: &HashSet<String>, p: &Path, kind: &str) -> bool {
    colour_of_map(p, kind)
        .file_name()
        .is_some_and(|n| files.contains(&n.to_string_lossy().to_ascii_lowercase()))
}

/// The key [`scan`] lists a maps-only map under: one per texture id and
/// kind, never a colour's id. The mod loader keeps one file per key (the
/// last mod's), so a colour from one mod and maps of the same texture from
/// another all survive; [`TexturePacks::new`] reads the real id from the
/// file name.
fn map_key(id: u64, kind: &str) -> u64 {
    let k = MAP_KINDS.iter().position(|&m| m == kind).unwrap_or(0) as u64 + 1;
    id ^ k.wrapping_mul(0x9e37_79b9_7f4a_7c15)
}

/// The key [`scan`] lists a detailed mesh under (see [`map_key`]).
fn mesh_key(hash: u64) -> u64 {
    hash ^ 0xd1b5_4a32_d192_ed03
}

/// A detailed mesh file (`<hash>.mesh`).
fn is_mesh(p: &Path) -> bool {
    p.extension().is_some_and(|e| e.eq_ignore_ascii_case("mesh"))
}

/// `<stem>.png` for the map `<stem>_<kind>.png`.
fn colour_of_map(map: &Path, kind: &str) -> PathBuf {
    let stem = map.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let base = &stem[..stem.len().saturating_sub(kind.len() + 1)];
    map.with_file_name(format!("{base}.png"))
}

/// GS alpha (0-128) to PNG alpha (0-255) and back.
fn alpha_out(a: u32) -> u32 {
    (a * 2).min(255)
}
fn alpha_in(a: u32) -> u32 {
    a.div_ceil(2)
}

pub fn decode_png(path: &Path) -> Result<(u32, u32, Vec<u32>), String> {
    decode_png_as(path, true)
}

/// `gs_alpha`: convert alpha to the GS range (colour); off for material maps.
pub fn decode_png_as(path: &Path, gs_alpha: bool) -> Result<(u32, u32, Vec<u32>), String> {
    let t0 = std::time::Instant::now();
    let r = decode_png_inner(path, gs_alpha);
    DECODED.fetch_add(1, Relaxed);
    DECODE_US.fetch_add(t0.elapsed().as_micros() as u64, Relaxed);
    r
}

static DECODED: AtomicU64 = AtomicU64::new(0);
static DECODE_US: AtomicU64 = AtomicU64::new(0);

/// Pack PNGs decoded so far and the time they took (for the boot log).
pub fn decode_stats() -> (u64, std::time::Duration) {
    (DECODED.load(Relaxed), std::time::Duration::from_micros(DECODE_US.load(Relaxed)))
}

fn decode_png_inner(path: &Path, gs_alpha: bool) -> Result<(u32, u32, Vec<u32>), String> {
    let f = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut dec = png::Decoder::new(std::io::BufReader::new(f));
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut r = dec.read_info().map_err(|e| e.to_string())?;
    let mut buf = vec![0; r.output_buffer_size().ok_or("image too large")?];
    let info = r.next_frame(&mut buf).map_err(|e| e.to_string())?;
    let (w, h) = (info.width, info.height);
    let px = &buf[..info.buffer_size()];
    let ch = match info.color_type {
        png::ColorType::Rgba => 4,
        png::ColorType::Rgb => 3,
        png::ColorType::GrayscaleAlpha => 2,
        png::ColorType::Grayscale => 1,
        png::ColorType::Indexed => return Err("indexed PNG not expanded".into()),
    };
    let mut texels = Vec::with_capacity((w * h) as usize);
    for p in px.chunks_exact(ch) {
        let (r, g, b, a) = match ch {
            4 => (p[0], p[1], p[2], p[3]),
            3 => (p[0], p[1], p[2], 255),
            2 => (p[0], p[0], p[0], p[1]),
            _ => (p[0], p[0], p[0], 255),
        };
        let a = if gs_alpha {
            alpha_in(u32::from(a))
        } else {
            u32::from(a)
        };
        texels.push(u32::from(r) | u32::from(g) << 8 | u32::from(b) << 16 | a << 24);
    }
    Ok((w, h, texels))
}

pub fn encode_png(path: &Path, w: u32, h: u32, texels: &[u32]) -> Result<(), String> {
    let f = std::fs::File::create(path).map_err(|e| e.to_string())?;
    let mut enc = png::Encoder::new(BufWriter::new(f), w, h);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut wr = enc.write_header().map_err(|e| e.to_string())?;
    let mut data = Vec::with_capacity(texels.len() * 4);
    for &t in texels {
        data.extend_from_slice(&[
            t as u8,
            (t >> 8) as u8,
            (t >> 16) as u8,
            alpha_out(t >> 24) as u8,
        ]);
    }
    wr.write_image_data(&data).map_err(|e| e.to_string())
}

mod ahead;
mod kept;

/// The packs of all loaded mods, plus the optional dump.
pub struct TexturePacks {
    files: HashMap<u64, PathBuf>,
    /// Maps from maps-only packs, by texture id, in load order (a later
    /// map of the same kind wins over earlier ones and over the maps
    /// beside the colour file).
    maps: HashMap<u64, Vec<PathBuf>>,
    /// Detailed meshes by the original mesh's hash (later mods win).
    meshes: HashMap<u64, PathBuf>,
    loaded: kept::Kept<u64>,
    /// Looks' colours by (texture id, look bit), see `look_replace`.
    look_loaded: kept::Kept<(u64, u32)>,
    dump: Option<Dumper>,
    /// Upscaled-set colour files by id: index 0 enhanced, 1 remastered.
    sets: HashMap<u64, [Option<PathBuf>; 2]>,
    /// [`COLOUR_SET`] when `loaded` was filled.
    set_now: u8,
    /// Look mods' colour files by id, with their look bit ([`LOOKS`]).
    look_colours: HashMap<u64, Vec<(PathBuf, u32)>>,
    /// Look mods' detailed meshes by the original mesh's hash.
    look_meshes: HashMap<u64, Vec<(PathBuf, u32)>>,
    /// [`LOOKS`] when `loaded` was filled.
    looks_now: u32,
    /// [`EDGE_FIX`] when `loaded` was filled.
    edges_now: bool,
    /// Background reading ([`BACKGROUND`]), started on first use.
    loader: Option<Loader>,
    /// Reading for areas not reached yet ([`TextureReplacer::prefetch_ahead`]).
    ahead: Option<ahead::Ahead>,
    /// The textures of its newest list.
    wanted: HashSet<u64>,
    /// Tests: background or not regardless of [`BACKGROUND`].
    force_background: Option<bool>,
}

struct Dumper {
    seen: HashSet<u64>,
    tx: Sender<(u64, u32, u32, Vec<u32>)>,
}

impl TexturePacks {
    /// `files` in load order: a later file for the same id wins.
    pub fn new(files: Vec<(u64, PathBuf)>, dump_dir: Option<PathBuf>) -> TexturePacks {
        let dump = dump_dir.and_then(|dir| {
            std::fs::create_dir_all(&dir).ok()?;
            let mut seen = HashSet::new();
            let mut existing = Vec::new();
            scan(&dir, &mut existing);
            seen.extend(existing.into_iter().map(|(id, _)| id));
            let (tx, rx) = channel::<(u64, u32, u32, Vec<u32>)>();
            std::thread::Builder::new()
                .name("texture dump".into())
                .spawn(move || {
                    for (id, w, h, t) in rx {
                        let p = dir.join(format!("{id:016x}.png"));
                        if let Err(e) = encode_png(&p, w, h, &t) {
                            eprintln!("mods: texture dump {}: {e}", p.display());
                        }
                    }
                })
                .ok()?;
            Some(Dumper { seen, tx })
        });
        let mut colours = HashMap::new();
        let mut maps: HashMap<u64, Vec<PathBuf>> = HashMap::new();
        let mut meshes = HashMap::new();
        for (key, p) in files {
            // Maps and meshes are listed under keys of their own
            // ([`map_key`]); their names carry the id.
            let named = p.file_name().and_then(|n| id_of(&n.to_string_lossy()));
            if is_mesh(&p) {
                if let Some(id) = named {
                    meshes.insert(id, p);
                }
            } else if map_kind(&p).is_some() {
                let id = named.unwrap_or(key);
                maps.entry(id).or_default().push(p);
            } else {
                colours.insert(key, p);
            }
        }
        TexturePacks {
            files: colours,
            maps,
            meshes,
            loaded: kept::Kept::new(),
            look_loaded: kept::Kept::new(),
            wanted: HashSet::new(),
            dump,
            sets: HashMap::new(),
            set_now: COLOUR_SET.load(Relaxed),
            look_colours: HashMap::new(),
            look_meshes: HashMap::new(),
            looks_now: LOOKS.load(Relaxed),
            edges_now: EDGE_FIX.load(Relaxed),
            loader: None,
            ahead: None,
            force_background: None,
        }
    }

    /// Adds the look mods' colours and meshes (`(key, path, look bit)`, as
    /// [`scan`] lists them; see [`look_of_mod`]). Maps-only files of a look
    /// mod are not supported (left out).
    pub fn with_looks(mut self, files: Vec<(u64, PathBuf, u32)>) -> TexturePacks {
        for (key, p, look) in files {
            let named = p.file_name().and_then(|n| id_of(&n.to_string_lossy()));
            if is_mesh(&p) {
                if let Some(id) = named {
                    self.look_meshes.entry(id).or_default().push((p, look));
                }
            } else if map_kind(&p).is_none() {
                self.look_colours.entry(key).or_default().push((p, look));
            }
        }
        self
    }

    /// The look file turned on now among `v` (the last one listed wins).
    fn look_pick(v: Option<&Vec<(PathBuf, u32)>>, looks: u32) -> Option<&PathBuf> {
        Self::look_pick_bit(v, looks).map(|(p, _)| p)
    }

    /// [`Self::look_pick`] with the look's bit.
    fn look_pick_bit(v: Option<&Vec<(PathBuf, u32)>>, looks: u32) -> Option<(&PathBuf, u32)> {
        v?.iter().rev().find(|(_, l)| looks & l != 0).map(|(p, l)| (p, *l))
    }

    /// Adds the upscaled sets' colour files (`(id, path, set)`, see
    /// [`set_of_mod`]).
    pub fn with_sets(mut self, files: Vec<(u64, PathBuf, u8)>) -> TexturePacks {
        for (id, p, set) in files {
            if let Some(slot) = (set as usize).checked_sub(1).filter(|&i| i < 2) {
                self.sets.entry(id).or_default()[slot] = Some(p);
            }
        }
        self
    }

    /// The colour file for `id` and its set (0 = another mod's, 1/2 an
    /// upscaled set's), if any. Looks' colours are not here: only their own
    /// meshes wear them (`look_replace`).
    fn colour_for(&self, id: u64) -> Option<(&PathBuf, usize)> {
        if let Some(p) = self.files.get(&id) {
            return Some((p, 0));
        }
        let s = self.sets.get(&id)?;
        let model = self.set_now == SET_ENHANCED && self.maps.contains_key(&id);
        (1..=self.set_now.min(2) as usize)
            .rev()
            .chain(model.then_some(SET_REMASTERED as usize))
            .find_map(|set| s[set - 1].as_ref().map(|p| (p, set)))
    }

    pub fn len(&self) -> usize {
        self.files.len()
    }

    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
            && self.maps.is_empty()
            && self.meshes.is_empty()
            && self.sets.is_empty()
            && self.look_colours.is_empty()
            && self.look_meshes.is_empty()
            && self.dump.is_none()
    }
}

/// Kinds listed but not read: no renderer draws with the `albedo` map yet
/// (4 MB of memory and a file to decode for each texture).
fn unread(kind: &str) -> bool {
    kind == "albedo"
}

/// The material map files beside a colour file (`<stem>_normal.png` and
/// so on), in [`MAP_KINDS`] order.
fn material_map_files(colour: &Path) -> Vec<(&'static str, PathBuf)> {
    let (Some(dir), Some(stem)) = (colour.parent(), colour.file_stem()) else {
        return Vec::new();
    };
    let stem = stem.to_string_lossy();
    MAP_KINDS
        .into_iter()
        .map(|kind| (kind, dir.join(format!("{stem}_{kind}.png"))))
        .filter(|(_, p)| p.is_file())
        .collect()
}

/// Decodes `paths` (colour or not, per `gs_alpha`), on threads of their
/// own when `parallel` and there is more than one; results in order.
type Decoded = Result<(u32, u32, Vec<u32>), String>;
fn decode_all(paths: &[(&Path, bool)], parallel: bool) -> Vec<Decoded> {
    if !parallel || paths.len() < 2 {
        return paths.iter().map(|(p, a)| decode_png_as(p, *a)).collect();
    }
    std::thread::scope(|sc| {
        let hs: Vec<_> = paths.iter().map(|(p, a)| sc.spawn(move || decode_png_as(p, *a))).collect();
        hs.into_iter().map(|h| h.join().unwrap_or_else(|_| Err("decoder panicked".into()))).collect()
    })
}

/// A replacement's files, decoded: the colour (if any), the maps beside
/// it, then `extra` (maps-only pack files, load order), each of which
/// replaces an earlier map of the same kind. Same result as decoding them
/// one after another.
fn load_files(colour: Option<&Path>, extra: Option<&Vec<PathBuf>>, parallel: bool) -> (Option<Decoded>, Vec<MaterialMap>) {
    let beside = colour.map(material_map_files).unwrap_or_default();
    let extra: Vec<(&'static str, &PathBuf)> =
        extra.into_iter().flatten().filter_map(|p| Some((map_kind(p)?, p))).collect();
    let mut jobs: Vec<(&Path, bool)> = Vec::new();
    if let Some(c) = colour {
        jobs.push((c, true));
    }
    jobs.extend(beside.iter().filter(|m| !unread(m.0)).map(|(_, p)| (p.as_path(), false)));
    jobs.extend(extra.iter().filter(|m| !unread(m.0)).map(|(_, p)| (p.as_path(), false)));
    let mut out = decode_all(&jobs, parallel).into_iter();
    let colour = colour.map(|_| out.next().unwrap_or_else(|| Err("missing".into())));
    let mut maps = Vec::new();
    for (kind, p) in &beside {
        if unread(kind) {
            maps.push(MaterialMap::new(kind, 0, 0, Vec::new()));
            continue;
        }
        match out.next() {
            Some(Ok((width, height, texels))) => maps.push(MaterialMap::new(kind, width, height, texels)),
            Some(Err(e)) => eprintln!("mods: texture {}: {e}", p.display()),
            None => {}
        }
    }
    for (kind, p) in &extra {
        if unread(kind) {
            maps.retain(|m| m.kind != *kind);
            maps.push(MaterialMap::new(kind, 0, 0, Vec::new()));
            continue;
        }
        match out.next() {
            Some(Ok((width, height, texels))) if width > 0 && height > 0 => {
                maps.retain(|m| m.kind != *kind);
                maps.push(MaterialMap::new(kind, width, height, texels));
            }
            Some(Ok(_)) | None => {}
            Some(Err(e)) => eprintln!("mods: texture {}: {e}", p.display()),
        }
    }
    (colour, maps)
}

impl TextureReplacer for TexturePacks {
    fn hd_mesh(&mut self, hash: u64) -> Option<Vec<u8>> {
        let p = self.meshes.get(&hash)?;
        match std::fs::read(p) {
            Ok(b) => Some(b),
            Err(e) => {
                eprintln!("mods: {}: {e}", p.display());
                None
            }
        }
    }

    fn has_hd_meshes(&self) -> bool {
        !self.meshes.is_empty() || !self.look_meshes.is_empty()
    }

    fn look_mesh(&mut self, hash: u64, looks: u32) -> Option<Vec<u8>> {
        let p = Self::look_pick(self.look_meshes.get(&hash), looks)?;
        match std::fs::read(p) {
            Ok(b) => Some(b),
            Err(e) => {
                eprintln!("mods: {}: {e}", p.display());
                None
            }
        }
    }

    fn has_look_mesh(&self, hash: u64) -> bool {
        self.look_meshes.contains_key(&hash)
    }

    fn hd_files(&self, hash: u64, looks: u32) -> Option<sor_gs::tex::HdFiles> {
        let has_look = self.look_meshes.contains_key(&hash);
        Some(sor_gs::tex::HdFiles {
            hd: self.meshes.get(&hash).cloned(),
            has_look,
            look: if has_look { Self::look_pick(self.look_meshes.get(&hash), looks).cloned() } else { None },
        })
    }

    fn look_replace(&mut self, t: &Texture, mesh_hash: u64) -> Option<Arc<Replacement>> {
        self.sync_choice();
        // The look that gave this mesh, and its colour for this texture.
        let (_, bit) = Self::look_pick_bit(self.look_meshes.get(&mesh_hash), self.looks_now)?;
        if let Some(r) = self.look_loaded.get(&(t.id, bit)) {
            return r;
        }
        let path = self.look_colours.get(&t.id).and_then(|v| v.iter().rev().find(|(_, l)| *l == bit)).map(|(p, _)| p.clone());
        let Some(p) = path else {
            self.look_loaded.insert((t.id, bit), None);
            return None;
        };
        let set = 3 + bit.trailing_zeros() as usize;
        let plan = Plan { id: t.id, colour: Some((p, set)), extra: None, game: (0, 0, Vec::new()), edges: false, look: bit };
        // In the background like the packs: None while it is read (the
        // caller draws the pack's or the game's colour meanwhile).
        // SOR_LOOK_SYNC=1: read here, as before.
        let sync = std::env::var("SOR_LOOK_SYNC").is_ok_and(|v| v.trim() == "1");
        if self.background() && !sync {
            self.take_finished();
            if let Some(r) = self.look_loaded.get(&(t.id, bit)) {
                return r;
            }
            if self.loader.as_ref().is_some_and(|l| l.look_asked.contains(&(t.id, bit))) {
                return None;
            }
            if self.loader.is_none() {
                self.loader = Loader::new();
            }
            if let Some(l) = self.loader.as_mut() {
                READING.fetch_add(1, Relaxed);
                match l.tx.send((l.gen, plan)) {
                    Ok(()) => {
                        l.look_asked.insert((t.id, bit));
                        return None;
                    }
                    Err(e) => {
                        READING.fetch_sub(1, Relaxed);
                        let r = e.0 .1.run(true);
                        self.look_loaded.insert((t.id, bit), r.clone());
                        return r;
                    }
                }
            }
        }
        let r = plan.run(true);
        self.look_loaded.insert((t.id, bit), r.clone());
        r
    }

    fn replace(&mut self, t: &Texture) -> Option<Arc<Replacement>> {
        if let Some(d) = &mut self.dump {
            if d.seen.insert(t.id) {
                let _ = d.tx.send((t.id, t.width, t.height, t.texels.clone()));
            }
        }
        self.sync_choice();
        self.take_finished();
        if let Some(r) = self.loaded.get(&t.id) {
            return r;
        }
        if let Some(r) = self.take_ahead(t.id) {
            return Some(r);
        }
        if self.background() && self.ask(t) {
            return None;
        }
        let r = self.build(t, true);
        self.loaded.insert(t.id, r.clone());
        r
    }

    fn replace_ui(&mut self, t: &Texture) -> Option<Arc<Replacement>> {
        let r = self.replace(t);
        if r.is_some() {
            self.loaded.pin(&t.id);
        }
        r
    }

    fn new_area(&mut self) {
        self.loaded.new_area();
        self.look_loaded.new_area();
    }

    fn trim(&mut self) {
        // One allowance for what is kept and what is read ahead.
        let cap = ahead::cap();
        let (mut gone, stays) = self.loaded.trim(cap, &self.wanted);
        gone.extend(self.look_loaded.trim(0, &HashSet::new()).0);
        if let Some(a) = &self.ahead {
            a.set_cap(cap - stays);
        }
        if !gone.is_empty() {
            // Hundreds of MB at times: not on the render thread.
            let _ = std::thread::Builder::new().name("texture packs freed".into()).spawn(move || drop(gone));
        }
    }

    fn held(&mut self) -> [usize; 3] {
        let ([now, old], [look, old_look]) = (self.loaded.bytes(), self.look_loaded.bytes());
        [now + look, old + old_look, self.ahead.as_ref().map_or(0, |a| a.held())]
    }

    fn pending(&mut self, id: u64) -> bool {
        self.take_finished();
        self.loader.as_ref().is_some_and(|l| l.asked.contains(&id))
    }

    fn prefetch(&mut self, ts: &[&Texture]) {
        self.sync_choice();
        if self.background() {
            self.take_finished();
            for t in ts {
                if !self.loaded.has(&t.id) && self.take_ahead(t.id).is_none() {
                    self.ask(t);
                }
            }
            return;
        }
        for t in ts {
            if !self.loaded.has(&t.id) {
                self.take_ahead(t.id);
            }
        }
        let mut seen = HashSet::new();
        let want: Vec<&Texture> = ts
            .iter()
            .copied()
            .filter(|t| !self.loaded.has(&t.id) && seen.insert(t.id))
            .filter(|t| self.colour_for(t.id).is_some() || self.maps.contains_key(&t.id))
            .collect();
        if want.len() < 2 {
            return;
        }
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(2, 16);
        let next = std::sync::atomic::AtomicUsize::new(0);
        let me = &*self;
        let built: Vec<(u64, Option<Arc<Replacement>>)> = std::thread::scope(|sc| {
            let hs: Vec<_> = (0..threads.min(want.len()))
                .map(|_| {
                    sc.spawn(|| {
                        let mut out = Vec::new();
                        loop {
                            let i = next.fetch_add(1, Relaxed);
                            let Some(t) = want.get(i) else { break };
                            out.push((t.id, me.build(t, false)));
                        }
                        out
                    })
                })
                .collect();
            hs.into_iter().flat_map(|h| h.join().unwrap_or_default()).collect()
        });
        for (id, r) in built {
            self.loaded.insert(id, r);
        }
    }

    fn prefetch_ahead(&mut self, mut ts: Vec<Texture>) {
        self.sync_choice();
        self.take_finished();
        self.wanted = ts.iter().map(|t| t.id).collect();
        let mut seen = HashSet::new();
        let mut want = Vec::new();
        for t in &mut ts {
            let asked = self.loader.as_ref().is_some_and(|l| l.asked.contains(&t.id));
            if asked || self.loaded.has(&t.id) || !seen.insert(t.id) {
                continue;
            }
            // The texels are moved, not copied: a few hundred textures
            // come at once, on the render thread.
            if let Some(plan) = self.plan_with(t.id, || (t.width, t.height, std::mem::take(&mut t.texels))) {
                want.push(plan);
            }
        }
        if want.is_empty() && self.ahead.is_none() {
            return;
        }
        if self.ahead.is_none() {
            self.ahead = ahead::Ahead::new(ahead::cap());
        }
        if let Some(a) = self.ahead.as_mut() {
            a.want(want, ts);
        }
    }
}

impl TexturePacks {
    /// Follows a change of texture set or looks: what was loaded for the
    /// old choice is dropped.
    fn sync_choice(&mut self) {
        let set = COLOUR_SET.load(Relaxed);
        let looks = LOOKS.load(Relaxed);
        let edges = EDGE_FIX.load(Relaxed);
        if set != self.set_now || looks != self.looks_now || edges != self.edges_now {
            self.set_now = set;
            self.looks_now = looks;
            self.edges_now = edges;
            self.loaded.clear();
            self.look_loaded.clear();
            if let Some(a) = self.ahead.as_mut() {
                a.clear();
            }
            if let Some(l) = self.loader.as_mut() {
                // Files still being read are for the old choice.
                l.gen += 1;
                l.asked.clear();
                l.look_asked.clear();
            }
        }
    }

    fn background(&self) -> bool {
        self.force_background.unwrap_or_else(|| BACKGROUND.load(Relaxed))
    }

    /// What reading `t`'s replacement takes; None: there is none.
    fn plan(&self, t: &Texture) -> Option<Plan> {
        self.plan_with(t.id, || (t.width, t.height, t.texels.clone()))
    }

    /// [`Self::plan`] for texture `id`; `game` gives its own colour (width,
    /// height, texels) if the plan needs it.
    fn plan_with(&self, id: u64, game: impl FnOnce() -> (u32, u32, Vec<u32>)) -> Option<Plan> {
        let extra = self.maps.get(&id).cloned();
        let colour = self.colour_for(id).map(|(p, set)| (p.clone(), set));
        if colour.is_none() && extra.is_none() {
            return None;
        }
        let edges = self.edges_now;
        let upscaled = colour.as_ref().is_some_and(|(_, set)| matches!(set, 1 | 2));
        let game = if colour.is_none() || upscaled { game() } else { (0, 0, Vec::new()) };
        Some(Plan { id, colour, extra, game, edges, look: 0 })
    }

    /// Background mode: has `t`'s files read on the loader threads.
    /// False when there is nothing to read (`loaded` then says None) or
    /// the threads could not start (the caller reads it itself).
    fn ask(&mut self, t: &Texture) -> bool {
        if self.loader.as_ref().is_some_and(|l| l.asked.contains(&t.id)) {
            return true;
        }
        let Some(plan) = self.plan(t) else {
            self.loaded.insert(t.id, None);
            return true;
        };
        if self.loader.is_none() {
            self.loader = Loader::new();
        }
        let Some(l) = self.loader.as_mut() else { return false };
        if let Some(a) = &self.ahead {
            a.skip(t.id);
        }
        READING.fetch_add(1, Relaxed);
        if l.tx.send((l.gen, plan)).is_err() {
            READING.fetch_sub(1, Relaxed);
            return false;
        }
        l.asked.insert(t.id);
        true
    }

    /// A replacement read ahead, now needed: into `loaded`.
    fn take_ahead(&mut self, id: u64) -> Option<Arc<Replacement>> {
        let r = self.ahead.as_mut()?.take(id)?;
        self.loaded.insert(id, Some(Arc::clone(&r)));
        Some(r)
    }

    /// Replacements the loader threads have finished, into `loaded`.
    fn take_finished(&mut self) {
        let Some(l) = self.loader.as_mut() else { return };
        let done: Vec<_> = l.rx.lock().unwrap_or_else(|e| e.into_inner()).try_iter().collect();
        for (gen, id, look, r) in done {
            if gen != l.gen {
                continue;
            }
            if look != 0 {
                l.look_asked.remove(&(id, look));
                self.look_loaded.insert((id, look), r);
            } else {
                l.asked.remove(&id);
                self.loaded.insert(id, r);
            }
        }
    }

    /// The replacement for `t` from the files (no cache). `parallel`:
    /// decode its files on threads of their own.
    fn build(&self, t: &Texture, parallel: bool) -> Option<Arc<Replacement>> {
        self.plan(t)?.run(parallel)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sor_gs::regs::Tex0;

    #[test]
    fn names() {
        assert_eq!(id_of("00000000000000ff.png"), Some(255));
        assert_eq!(id_of("1a2b3c4d5e6f7a8b_gate.png"), Some(0x1a2b3c4d5e6f7a8b));
        assert_eq!(id_of("1a2b.png"), None);
    }

    #[test]
    fn an_area_seen_again_reads_the_same_again() {
        let dir = std::env::temp_dir().join(format!("sor-mod-trim-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for id in 1u32..=2 {
            encode_png(&dir.join(format!("{id:016x}.png")), 2, 1, &[0x8000_0000 | id, 0x4000_0100 | id]).unwrap();
            for (k, v) in [("normal", 0x40ff_8081), ("roughness", 0xff12_1212), ("albedo", 0xff00_0001)] {
                encode_png(&dir.join(format!("{id:016x}_{k}.png")), 1, 1, &[v]).unwrap();
            }
        }
        let mut files = Vec::new();
        scan(&dir, &mut files);
        let mut p = TexturePacks::new(files, None);
        p.force_background = Some(false);
        let tex = |id| Texture { id, width: 1, height: 1, texels: vec![0x8012_3456], tex0: Tex0(0) };
        let first = p.replace(&tex(1)).unwrap();
        // The normal map whole, the grey one a byte a texel, the one nobody
        // draws with not at all.
        let m: Vec<_> = first.maps.iter().map(|m| (m.kind, m.rgba().into_owned(), m.bytes())).collect();
        assert_eq!(m, [("normal", vec![0x80ff_8081], 4), ("roughness", vec![0xff12_1212], 1), ("albedo", vec![], 0)]);
        p.replace_ui(&tex(2)).unwrap();
        p.new_area();
        p.loaded.trim(0, &HashSet::new());
        assert!(!p.loaded.has(&1) && p.loaded.has(&2), "the menu's stays");
        assert_eq!(p.replace(&tex(1)).unwrap(), first);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn background_loading_gives_the_same_a_moment_later() {
        let dir = std::env::temp_dir().join(format!("sor-mod-bg-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let a = dir.join("a").join("textures");
        std::fs::create_dir_all(&a).unwrap();
        for id in 1u32..=4 {
            encode_png(&a.join(format!("{id:016x}.png")), 2, 1, &[0x8000_0000 | id, 0x4000_0100 | id]).unwrap();
            encode_png(&a.join(format!("{id:016x}_normal.png")), 1, 1, &[0x8000_0011]).unwrap();
        }
        let files = || {
            let mut t = Vec::new();
            scan(&a, &mut t);
            t
        };
        let tex = |id| Texture { id, width: 1, height: 1, texels: vec![0x8012_3456], tex0: Tex0(0) };
        let mut wait = TexturePacks::new(files(), None);
        wait.force_background = Some(false);
        let mut bg = TexturePacks::new(files(), None);
        bg.force_background = Some(true);
        let t = tex(2);
        assert!(bg.replace(&t).is_none(), "nothing yet: the game's own texture is drawn");
        // (Such small files may be read already here and below.)
        assert!(bg.pending(2) || bg.loaded.has(&2));
        assert!(bg.replace(&tex(77)).is_none());
        assert!(!bg.pending(77), "no pack file: nothing to wait for");
        let r = loop {
            if let Some(r) = bg.replace(&t) {
                break r;
            }
            // (It may finish between the two calls: then the next
            // replace gives it.)
            std::thread::sleep(std::time::Duration::from_millis(5));
        };
        assert!(!bg.pending(2));
        let w = wait.replace(&t).unwrap();
        assert_eq!((r.id, r.width, &r.texels, r.maps.len()), (w.id, w.width, &w.texels, w.maps.len()));
        let refs = [tex(3), tex(4)];
        bg.prefetch(&refs.iter().collect::<Vec<_>>());
        assert!([3, 4].iter().all(|id| bg.pending(*id) || bg.loaded.has(id)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Read ahead for the next areas: `replace` then has them at once, the
    /// warm-up's count stays 0, and what a new list leaves out is dropped.
    #[test]
    fn reading_ahead_gives_the_same_at_once() {
        let dir = std::env::temp_dir().join(format!("sor-mod-ahead-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let a = dir.join("a").join("textures");
        std::fs::create_dir_all(&a).unwrap();
        for id in 1u32..=3 {
            encode_png(&a.join(format!("{id:016x}.png")), 2, 1, &[0x8000_0000 | id, 0x4000_0100 | id]).unwrap();
        }
        let packs = || {
            let mut t = Vec::new();
            scan(&a, &mut t);
            let mut p = TexturePacks::new(t, None);
            p.force_background = Some(true);
            p
        };
        let tex = |id| Texture { id, width: 1, height: 1, texels: vec![0x8012_3456], tex0: Tex0(0) };
        let settle = |p: &mut TexturePacks, n: usize| {
            for _ in 0..1000 {
                if p.ahead.as_mut().is_some_and(|a| a.ready() == n) {
                    return;
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            panic!("not read");
        };
        let mut p = packs();
        p.prefetch_ahead(vec![tex(1), tex(2), tex(2), tex(77)]);
        settle(&mut p, 2);
        let r = p.replace(&tex(1)).expect("at once");
        let mut wait = packs();
        wait.force_background = Some(false);
        let w = wait.replace(&tex(1)).unwrap();
        assert_eq!((r.id, r.width, &r.texels), (w.id, w.width, &w.texels));
        assert!(!p.pending(1));
        // Another list: 2 is no longer wanted, 1 is loaded already.
        p.prefetch_ahead(vec![tex(3), tex(1)]);
        settle(&mut p, 1);
        assert!(p.take_ahead(2).is_none());
        assert!(p.replace(&tex(3)).is_some());
        // A new choice of set drops everything read ahead.
        p.prefetch_ahead(vec![tex(2)]);
        settle(&mut p, 1);
        p.ahead.as_mut().unwrap().clear();
        assert_eq!(p.ahead.as_mut().unwrap().ready(), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn prefetch_gives_what_replace_gives() {
        let dir = std::env::temp_dir().join(format!("sor-mod-prefetch-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (a, b) = (dir.join("a").join("textures"), dir.join("b").join("textures"));
        std::fs::create_dir_all(&a).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        for id in 1u32..=6 {
            encode_png(&a.join(format!("{id:016x}.png")), 2, 1, &[0x8000_0000 | id, 0x4000_0100 | id]).unwrap();
            for (k, v) in [("normal", 0x11), ("roughness", 0x12), ("ao", 0x13)] {
                encode_png(&a.join(format!("{id:016x}_{k}.png")), 1, 1, &[0x8000_0000 | v | id << 8]).unwrap();
            }
            // A maps-only pack over it, and one with maps only.
            encode_png(&b.join(format!("{id:016x}_roughness.png")), 1, 1, &[0x8000_0077]).unwrap();
            encode_png(&b.join(format!("{:016x}_normal.png", id + 100)), 1, 1, &[0x8000_0066]).unwrap();
        }
        let files = || {
            let mut joined: HashMap<u64, PathBuf> = HashMap::new();
            for d in [&a, &b] {
                let mut t = Vec::new();
                scan(d, &mut t);
                joined.extend(t);
            }
            let mut v: Vec<(u64, PathBuf)> = joined.into_iter().collect();
            v.sort();
            v
        };
        let texs: Vec<Texture> = (1u64..=6)
            .chain(101..=106)
            .chain([999])
            .map(|id| Texture { id, width: 1, height: 1, texels: vec![0x8012_3456], tex0: Tex0(0) })
            .collect();
        let mut one = TexturePacks::new(files(), None);
        let mut ahead = TexturePacks::new(files(), None);
        one.force_background = Some(false);
        ahead.force_background = Some(false);
        let refs: Vec<&Texture> = texs.iter().collect();
        ahead.prefetch(&refs);
        for t in &texs {
            let (x, y) = (one.replace(t), ahead.replace(t));
            assert_eq!(x.is_some(), y.is_some(), "{:x}", t.id);
            if let (Some(x), Some(y)) = (x, y) {
                assert_eq!((x.id, x.width, x.height, &x.texels), (y.id, y.width, y.height, &y.texels));
                let m = |r: &Replacement| r.maps.iter().map(|m| (m.kind, m.width, m.height, m.texels.clone())).collect::<Vec<_>>();
                assert_eq!(m(&x), m(&y));
            }
        }
        let r = one.replace(&texs[0]).unwrap();
        let kinds: Vec<&str> = r.maps.iter().map(|m| m.kind).collect();
        assert_eq!(kinds, vec!["normal", "ao", "roughness"], "the maps-only roughness replaces the one beside the colour");
        assert!(one.replace(&texs[6]).is_some(), "maps only");
        assert!(one.replace(&texs[12]).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn maps_only_packs() {
        let dir = std::env::temp_dir().join(format!("sor-mod-maps-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (a, b) = (dir.join("a"), dir.join("b"));
        std::fs::create_dir_all(&a).unwrap();
        std::fs::create_dir_all(b.join("sub")).unwrap();
        // Pack a: colour + normal + roughness for 0xabc.
        encode_png(&a.join("0000000000000abc.png"), 2, 1, &[0x8000_0001, 0x8000_0002]).unwrap();
        encode_png(&a.join("0000000000000abc_normal.png"), 1, 1, &[0x8000_0011]).unwrap();
        encode_png(&a.join("0000000000000abc_roughness.png"), 1, 1, &[0x8000_0012]).unwrap();
        // Pack b (later): maps only, for 0xabc (overrides roughness) and 0xdef.
        encode_png(&b.join("sub").join("0000000000000abc_roughness.png"), 1, 1, &[0x8000_0022]).unwrap();
        encode_png(&b.join("sub").join("0000000000000abc_sss.png"), 1, 1, &[0x8000_0023]).unwrap();
        encode_png(&b.join("0000000000000def_metal.png"), 1, 1, &[0x8000_0024]).unwrap();
        let mut files = Vec::new();
        scan(&a, &mut files);
        assert_eq!(files.len(), 1, "maps beside their colour are not listed");
        scan(&b, &mut files);
        assert_eq!(files.len(), 4);
        let mut packs = TexturePacks::new(files, None);
        assert_eq!(packs.len(), 1);
        let tex = |id: u64| Texture { id, width: 1, height: 1, texels: vec![0x8012_3456], tex0: Tex0(0) };
        let r = packs.replace(&tex(0xabc)).unwrap();
        assert_eq!(r.texels, vec![0x8000_0001, 0x8000_0002]);
        let kinds: Vec<(&str, u32)> = r.maps.iter().map(|m| (m.kind, m.rgba()[0] & 0xff)).collect();
        assert_eq!(kinds, vec![("normal", 0x11), ("roughness", 0x22), ("sss", 0x23)]);
        // Maps only: the game's own texels, with the maps.
        let r = packs.replace(&tex(0xdef)).unwrap();
        assert_eq!((r.id, r.width, r.texels.clone()), (0xdef, 1, vec![0x8012_3456]));
        assert_eq!(r.maps[0].kind, "metal");
        assert!(packs.replace(&tex(0x123)).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Several mods as the mod loader joins them (one file per listed key,
    /// the later mod's): an upscale pack's colour and a later maps-only
    /// pack's maps of the same texture all reach the renderer, and so do a
    /// mod's detailed meshes.
    /// Imported character models get their own look bits (never the
    /// female Octavianus' one), the same bit again on a second load.
    #[test]
    fn imported_looks_get_their_own_bits() {
        let a = register_look("test-import-a", "A", "Agrippa").unwrap();
        let b = register_look("test-import-b", "B", "octavianus").unwrap();
        assert_ne!(a, LOOK_OCTAVIANUS_FEMALE);
        assert_ne!(a, b);
        assert_eq!(a.count_ones(), 1);
        assert_eq!(register_look("test-import-a", "A", "agrippa"), Some(a));
        assert_eq!(look_of_mod("test-import-b"), Some(b));
        assert_eq!(look_of_mod("octavianus-female"), Some(LOOK_OCTAVIANUS_FEMALE));
        let l = imported_looks();
        assert!(l.iter().any(|x| x.id == "test-import-a" && x.character == "agrippa"));
    }

    /// A look mod's colour and mesh are drawn only while its look is on;
    /// switching gives a fresh cache id (no stale GPU copy).
    #[test]
    fn look_mods_follow_the_switch() {
        let dir = std::env::temp_dir().join(format!("sor-mod-look-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (base, look) = (dir.join("base").join("textures"), dir.join("octavianus-female").join("textures"));
        std::fs::create_dir_all(&base).unwrap();
        std::fs::create_dir_all(&look).unwrap();
        std::fs::create_dir_all(dir.join("base").join("hd-meshes")).unwrap();
        std::fs::create_dir_all(dir.join("octavianus-female").join("hd-meshes")).unwrap();
        encode_png(&base.join("0000000000000abc.png"), 1, 1, &[0x8000_0001]).unwrap();
        encode_png(&look.join("0000000000000abc.png"), 1, 1, &[0x8000_0002]).unwrap();
        std::fs::write(dir.join("base").join("hd-meshes").join("00000000deadbeef.mesh"), b"remade").unwrap();
        std::fs::write(dir.join("octavianus-female").join("hd-meshes").join("00000000deadbeef.mesh"), b"female").unwrap();
        let (mut b, mut l) = (Vec::new(), Vec::new());
        scan(&base, &mut b);
        scan(&look, &mut l);
        assert_eq!(look_of_mod("octavianus-female"), Some(LOOK_OCTAVIANUS_FEMALE));
        let looks: Vec<(u64, PathBuf, u32)> = l.into_iter().map(|(k, p)| (k, p, LOOK_OCTAVIANUS_FEMALE)).collect();
        let mut packs = TexturePacks::new(b, None).with_looks(looks);
        let tex = Texture { id: 0xabc, width: 1, height: 1, texels: vec![0x8012_3456], tex0: Tex0(0) };
        LOOKS.store(0, Relaxed);
        let off = packs.replace(&tex).unwrap();
        assert_eq!(off.texels, vec![0x8000_0001]);
        assert_eq!(packs.hd_mesh(0xdead_beef).as_deref(), Some(&b"remade"[..]));
        assert!(packs.has_look_mesh(0xdead_beef));
        assert!(packs.look_mesh(0xdead_beef, 0).is_none());
        assert_eq!(packs.look_mesh(0xdead_beef, LOOK_OCTAVIANUS_FEMALE).as_deref(), Some(&b"female"[..]));
        LOOKS.store(LOOK_OCTAVIANUS_FEMALE, Relaxed);
        // The look's colour only on the look's own mesh; anything else
        // sharing the texture keeps the other mod's colour.
        assert_eq!(packs.replace(&tex).unwrap().texels, vec![0x8000_0001]);
        let on = packs.look_replace(&tex, 0xdead_beef).unwrap();
        assert_eq!(on.texels, vec![0x8000_0002]);
        assert_ne!(on.id, off.id);
        assert!(packs.look_replace(&tex, 0x1234).is_none());
        // The mesh files for a worker thread (`hd_files`).
        let f = packs.hd_files(0xdead_beef, LOOK_OCTAVIANUS_FEMALE).unwrap();
        assert!(f.has_look && f.hd.is_some() && f.look.as_ref().is_some_and(|p| p.starts_with(dir.join("octavianus-female"))));
        assert!(packs.hd_files(0xdead_beef, 0).unwrap().look.is_none());
        assert_eq!(packs.hd_files(0x1234, 0).unwrap(), sor_gs::tex::HdFiles::default());
        // In the background: None while the look's colour is read, then
        // the same colour as read in place.
        packs.force_background = Some(true);
        packs.look_loaded.clear();
        let t = std::time::Instant::now();
        let bg = loop {
            if let Some(r) = packs.look_replace(&tex, 0xdead_beef) {
                break r;
            }
            assert!(t.elapsed().as_secs() < 10, "look colour never arrived");
            std::thread::sleep(std::time::Duration::from_millis(2));
        };
        assert_eq!(bg.texels, on.texels);
        assert_eq!(bg.id, on.id);
        packs.force_background = None;
        LOOKS.store(0, Relaxed);
        assert!(packs.look_replace(&tex, 0xdead_beef).is_none());
        assert_eq!(packs.replace(&tex).unwrap().texels, vec![0x8000_0001]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn colours_maps_and_meshes_from_different_mods() {
        let dir = std::env::temp_dir().join(format!("sor-mod-join-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (up, pbr) = (dir.join("up").join("textures"), dir.join("pbr").join("textures"));
        std::fs::create_dir_all(&up).unwrap();
        std::fs::create_dir_all(&pbr).unwrap();
        std::fs::create_dir_all(dir.join("pbr").join("hd-meshes")).unwrap();
        encode_png(&up.join("0000000000000abc.png"), 1, 1, &[0x8000_0001]).unwrap();
        for (k, v) in [("normal", 0x11), ("roughness", 0x12), ("sss", 0x13), ("albedo", 0x14)] {
            encode_png(&pbr.join(format!("0000000000000abc_{k}.png")), 1, 1, &[0x8000_0000 | v]).unwrap();
        }
        std::fs::write(dir.join("pbr").join("hd-meshes").join("00000000deadbeef.mesh"), b"mesh").unwrap();
        let mut joined: HashMap<u64, PathBuf> = HashMap::new();
        for d in [&up, &pbr] {
            let mut t = Vec::new();
            scan(d, &mut t);
            joined.extend(t);
        }
        let mut files: Vec<(u64, PathBuf)> = joined.into_iter().collect();
        files.sort();
        let mut packs = TexturePacks::new(files, None);
        let tex = Texture { id: 0xabc, width: 1, height: 1, texels: vec![0x8012_3456], tex0: Tex0(0) };
        let r = packs.replace(&tex).unwrap();
        assert_eq!(r.texels, vec![0x8000_0001], "the upscale's colour is kept");
        let mut kinds: Vec<&str> = r.maps.iter().map(|m| m.kind).collect();
        kinds.sort();
        assert_eq!(kinds, vec!["albedo", "normal", "roughness", "sss"]);
        assert!(packs.has_hd_meshes());
        assert_eq!(packs.hd_mesh(0xdead_beef).as_deref(), Some(&b"mesh"[..]));
        assert!(packs.hd_mesh(0xabc).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn png_round_trip_and_replace() {
        let dir = std::env::temp_dir().join(format!("sor-mod-tex-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        let texels = vec![0x8011_2233, 0x0000_00ff, 0x4000_ff00, 0x80ff_0000];
        let p = dir.join("sub").join("0000000000000abc_x.png");
        encode_png(&p, 2, 2, &texels).unwrap();
        let (w, h, back) = decode_png(&p).unwrap();
        assert_eq!((w, h), (2, 2));
        assert_eq!(back, texels);
        encode_png(
            &dir.join("sub").join("0000000000000abc_x_normal.png"),
            1,
            1,
            &[0x80ff_8080],
        )
        .unwrap();
        for k in ["albedo", "sss"] {
            encode_png(&dir.join("sub").join(format!("0000000000000abc_x_{k}.png")), 1, 1, &[0x8080_8080]).unwrap();
        }
        let mut files = Vec::new();
        scan(&dir, &mut files);
        assert_eq!(files.len(), 1, "the normal, albedo and sss maps are not colour files");
        let mut packs = TexturePacks::new(files, Some(dir.join("dump")));
        let t = Texture {
            id: 0xabc,
            width: 1,
            height: 1,
            texels: vec![0],
            tex0: Tex0(0),
        };
        let r = packs.replace(&t).unwrap();
        assert_eq!((r.width, r.texels[2]), (2, 0x4000_ff00));
        assert_eq!(r.maps.len(), 3);
        assert_eq!(
            (r.maps[0].kind, r.maps[0].texels[0]),
            ("normal", 0xffff_8080)
        );
        assert_eq!((r.maps[1].kind, r.maps[2].kind), ("albedo", "sss"));
        let other = Texture { id: 5, ..t };
        assert!(packs.replace(&other).is_none());
        drop(packs);
        // The dump thread writes both textures.
        let mut dumped = Vec::new();
        for _ in 0..50 {
            dumped.clear();
            scan(&dir.join("dump"), &mut dumped);
            if dumped.len() == 2 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert_eq!(dumped.len(), 2);
        let _ = std::fs::remove_dir_all(dir);
    }
}
