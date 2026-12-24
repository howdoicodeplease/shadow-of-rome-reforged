//! Full PBR material sets for the game's textures.
//!
//! The PS2 textures are colour only, with the lighting painted in. This
//! tool turns each one into a complete material for the native renderer:
//!
//! | file | holds |
//! | --- | --- |
//! | `<id>_albedo.png` | the colour with the painted-in light taken out (for PBR lighting) |
//! | `<id>_normal.png` | tangent-space normal, +Y along +v |
//! | `<id>_roughness.png` | perceptual roughness |
//! | `<id>_metal.png` | metalness |
//! | `<id>_ao.png` | cavity / ambient occlusion |
//! | `<id>_height.png` | relief for parallax |
//! | `<id>_sss.png` | subsurface amount (skin 1, leaves/cloth a little) |
//!
//! Each texel is classified into a material class (skin, metal, gold,
//! leather, cloth, wood, stone, marble, sand, foliage, hair, plaster) from
//! its colour, its neighbourhood and the folder the extractor sorted the
//! texture into (player, enemies, weapons, levels); the class decides the
//! roughness, metalness, subsurface and how strong the relief is. Texture
//! atlases (a character's skin, belts and armour in one texture) get
//! per-texel classes. `materials.txt` overrides whole textures or boxes in
//! them when the guess is wrong (see [`Overrides`]).
//!
//! The pack holds maps only (no copy of the colour): the loader attaches
//! them to whichever colour wins for that id (the enhance step's upscale,
//! or the game's own texture). Maps are at most `--map-size` (512) wide,
//! read from the best colour available (the upscale when there is one).
//!
//! Deterministic and CPU-only: the same input gives the same files.

use std::collections::HashMap;
use std::fs;
use std::io::BufWriter;
use std::path::{Path, PathBuf};

use sor_native::pbr::{derive_maps, DeriveOptions};

// ---------------------------------------------------------------------
// Material classes.

/// What a texel is made of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Class {
    Skin,
    Hair,
    Cloth,
    Leather,
    Metal,
    Gold,
    Wood,
    Stone,
    Marble,
    Sand,
    Foliage,
    Plaster,
    /// Eye (sclera, iris): only from `materials.txt` boxes. Marked in the
    /// maps (metal byte 1, subsurface 255) for the renderer's eye gloss.
    Eye,
    /// Teeth: as [`Class::Eye`], metal byte 2.
    Teeth,
}

impl Class {
    pub const ALL: [Class; 12] = [
        Class::Skin,
        Class::Hair,
        Class::Cloth,
        Class::Leather,
        Class::Metal,
        Class::Gold,
        Class::Wood,
        Class::Stone,
        Class::Marble,
        Class::Sand,
        Class::Foliage,
        Class::Plaster,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Class::Skin => "skin",
            Class::Hair => "hair",
            Class::Cloth => "cloth",
            Class::Leather => "leather",
            Class::Metal => "metal",
            Class::Gold => "gold",
            Class::Wood => "wood",
            Class::Stone => "stone",
            Class::Marble => "marble",
            Class::Sand => "sand",
            Class::Foliage => "foliage",
            Class::Plaster => "plaster",
            Class::Eye => "eye",
            Class::Teeth => "teeth",
        }
    }

    /// Classes only hand boxes give (never picked from colour).
    pub const SPECIAL: [Class; 2] = [Class::Eye, Class::Teeth];

    pub fn parse(s: &str) -> Option<Class> {
        Class::ALL
            .into_iter()
            .chain(Class::SPECIAL)
            .find(|c| c.name().eq_ignore_ascii_case(s.trim()))
    }

    /// Physical parameters of the class.
    pub fn params(self) -> Params {
        let p = |roughness, metal, sss, relief| Params {
            roughness,
            metal,
            sss,
            relief,
        };
        match self {
            Class::Skin => p(0.48, 0.0, 1.0, 0.35),
            Class::Hair => p(0.55, 0.0, 0.25, 0.8),
            Class::Cloth => p(0.88, 0.0, 0.12, 0.9),
            Class::Leather => p(0.62, 0.0, 0.0, 1.0),
            Class::Metal => p(0.34, 1.0, 0.0, 0.7),
            Class::Gold => p(0.28, 1.0, 0.0, 0.7),
            Class::Wood => p(0.72, 0.0, 0.0, 1.1),
            Class::Stone => p(0.78, 0.0, 0.0, 1.3),
            Class::Marble => p(0.32, 0.0, 0.08, 0.6),
            Class::Sand => p(0.93, 0.0, 0.0, 1.4),
            Class::Foliage => p(0.62, 0.0, 0.45, 0.9),
            Class::Plaster => p(0.86, 0.0, 0.0, 0.9),
            Class::Eye => p(0.08, 0.0, 0.3, 0.05),
            Class::Teeth => p(0.25, 0.0, 0.4, 0.1),
        }
    }

    /// Colour used for the class in preview pictures.
    pub fn swatch(self) -> [u8; 3] {
        match self {
            Class::Skin => [240, 170, 140],
            Class::Hair => [60, 40, 30],
            Class::Cloth => [90, 90, 200],
            Class::Leather => [130, 70, 30],
            Class::Metal => [190, 200, 210],
            Class::Gold => [250, 200, 40],
            Class::Wood => [150, 100, 50],
            Class::Stone => [120, 120, 120],
            Class::Marble => [235, 235, 245],
            Class::Sand => [220, 200, 130],
            Class::Foliage => [60, 170, 60],
            Class::Plaster => [200, 180, 160],
            Class::Eye => [255, 255, 255],
            Class::Teeth => [255, 255, 200],
        }
    }
}

/// Per-class (and blended per-texel) material parameters.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Params {
    pub roughness: f32,
    pub metal: f32,
    /// Subsurface scattering amount, 0..1.
    pub sss: f32,
    /// Multiplier on the derived relief (normal slope and height range).
    pub relief: f32,
}

/// Where the extractor put a texture: sets how likely each class is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// player/, enemies-and-npcs/
    Character,
    /// weapons-and-armour/
    Weapon,
    /// levels/
    Level,
    /// ui/ and anything unknown: not given materials.
    Other,
}

impl Kind {
    pub fn of_folder(folder: &str) -> Kind {
        let f = folder.replace('\\', "/");
        if f.starts_with("player") || f.starts_with("enemies") {
            Kind::Character
        } else if f.starts_with("weapons") {
            Kind::Weapon
        } else if f.starts_with("levels") {
            Kind::Level
        } else {
            Kind::Other
        }
    }

    /// Prior weight of a class for textures of this kind.
    fn prior(self, c: Class) -> f32 {
        use Class::*;
        match self {
            Kind::Character => match c {
                Skin => 1.0,
                Hair => 0.8,
                Cloth => 1.0,
                Leather => 1.0,
                Metal => 0.8,
                Gold => 0.8,
                Wood => 0.15,
                Stone | Sand | Plaster => 0.02,
                Marble => 0.05,
                Foliage => 0.1,
                Eye | Teeth => 0.0,
            },
            Kind::Weapon => match c {
                Skin => 0.03,
                Hair => 0.2,
                Cloth => 0.6,
                Leather => 1.0,
                Metal => 1.4,
                Gold => 1.2,
                Wood => 1.0,
                Stone | Sand | Plaster => 0.05,
                Marble => 0.05,
                Foliage => 0.1,
                Eye | Teeth => 0.0,
            },
            Kind::Level | Kind::Other => match c {
                Skin => 0.05,
                Hair => 0.05,
                Cloth => 0.4,
                Leather => 0.2,
                Metal => 0.35,
                Gold => 0.35,
                Wood => 1.0,
                Stone => 1.0,
                Marble => 0.8,
                Sand => 1.0,
                Foliage => 1.0,
                Plaster => 1.0,
                Eye | Teeth => 0.0,
            },
        }
    }
}

// ---------------------------------------------------------------------
// Overrides (`materials.txt`).

/// Hand corrections, one per line:
///
/// ```text
/// # whole texture
/// 4628328b0fac6f33 = stone
/// # a box of it, in 0..1 texture coordinates (x0 y0 x1 y1), later lines win
/// b5aef9ee3e3a415f 0 0 0.52 0.5 = skin
/// # numbers after the class replace its parameters for that box
/// b5aef9ee3e3a415f 0.52 0 1 0.3 = leather roughness=0.5
/// ```
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Overrides {
    rules: HashMap<u64, Vec<Rule>>,
    /// `= skinzone` boxes: where a character texture's skin may be.
    zones: HashMap<u64, Vec<[f32; 4]>>,
}

#[derive(Debug, Clone, PartialEq)]
struct Rule {
    rect: [f32; 4],
    class: Class,
    roughness: Option<f32>,
    metal: Option<f32>,
    sss: Option<f32>,
    relief: Option<f32>,
    /// The way hair runs in the picture, radians (0 across, a quarter turn
    /// down): a box that is all hair.
    strand: Option<f32>,
    /// Hair boxes: only paint darker than this (brightness 0..1, averaged
    /// over the texels around) is hair. For dark hair, whose box can then
    /// take in the ear and the edge of the face.
    dark: Option<f32>,
}

impl Overrides {
    pub fn parse(text: &str) -> Result<Overrides, String> {
        let mut o = Overrides::default();
        for (n, line) in text.lines().enumerate() {
            let line = line.split('#').next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            let err = |m: &str| format!("materials.txt line {}: {m}", n + 1);
            let (lhs, rhs) = line
                .split_once('=')
                .ok_or_else(|| err("expected `id [x0 y0 x1 y1] = class`"))?;
            let mut l = lhs.split_whitespace();
            let id = l
                .next()
                .and_then(id_of)
                .ok_or_else(|| err("first word must be a 16-digit texture id"))?;
            let nums: Vec<f32> = l
                .map(|s| s.parse::<f32>().map_err(|_| err("bad number")))
                .collect::<Result<_, _>>()?;
            let rect = match nums.len() {
                0 => [0.0, 0.0, 1.0, 1.0],
                4 => [nums[0], nums[1], nums[2], nums[3]],
                _ => return Err(err("a box needs four numbers")),
            };
            // `= skinzone`: an area the skin may be in (see `skin_regions`).
            if matches!(rhs.trim().to_ascii_lowercase().as_str(), "skinzone" | "skin-zone" | "skin_zone") {
                o.zones.entry(id).or_default().push(rect);
                continue;
            }
            // `= class key=value ...`: the class is the first word, values follow.
            let mut r = rhs.split_whitespace();
            let class = r
                .next()
                .and_then(Class::parse)
                .ok_or_else(|| err("unknown class"))?;
            let mut rule = Rule {
                rect,
                class,
                roughness: None,
                metal: None,
                sss: None,
                relief: None,
                strand: None,
                dark: None,
            };
            for kv in r {
                let (k, v) = kv
                    .split_once('=')
                    .ok_or_else(|| err("expected key=value"))?;
                let v: f32 = v.parse().map_err(|_| err("bad value"))?;
                match k {
                    "roughness" | "rough" => rule.roughness = Some(v),
                    "metal" | "metallic" => rule.metal = Some(v),
                    "sss" => rule.sss = Some(v),
                    "relief" => rule.relief = Some(v),
                    "strand" => rule.strand = Some(v.to_radians()),
                    "dark" => rule.dark = Some(v),
                    _ => return Err(err("key must be roughness, metal, sss, relief, strand or dark")),
                }
            }
            o.rules.entry(id).or_default().push(rule);
        }
        Ok(o)
    }

    pub fn load(path: &Path) -> Result<Overrides, String> {
        match fs::read_to_string(path) {
            Ok(t) => Overrides::parse(&t),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Overrides::default()),
            Err(e) => Err(format!("{}: {e}", path.display())),
        }
    }

    pub fn has(&self, id: u64) -> bool {
        self.rules.contains_key(&id) || self.zones.contains_key(&id)
    }

    /// The `skinzone` boxes of a texture (empty: none marked).
    pub fn skin_zones(&self, id: u64) -> &[[f32; 4]] {
        self.zones.get(&id).map(Vec::as_slice).unwrap_or(&[])
    }

    /// Whether any texture has `skinzone` boxes (the file marks skin by
    /// hand, so character textures without boxes have no skin).
    pub fn marks_skin(&self) -> bool {
        !self.zones.is_empty()
    }

    /// Whether the texture has hair boxes.
    fn has_hair(&self, id: u64) -> bool {
        self.rules.get(&id).is_some_and(|r| r.iter().any(|r| r.class == Class::Hair))
    }

    /// The rule covering texel centre `(u, v)` (0..1), last one wins.
    fn at(&self, id: u64, u: f32, v: f32) -> Option<&Rule> {
        self.rules
            .get(&id)?
            .iter()
            .rev()
            .find(|r| u >= r.rect[0] && u < r.rect[2] && v >= r.rect[1] && v < r.rect[3])
    }
}

/// Id of a pack file from its name, if it starts with 16 hex digits.
pub fn id_of(name: &str) -> Option<u64> {
    let hex: String = name.chars().take(16).collect();
    (hex.len() == 16 && hex.chars().all(|c| c.is_ascii_hexdigit()))
        .then(|| u64::from_str_radix(&hex, 16).ok())
        .flatten()
}

// ---------------------------------------------------------------------
// Image helpers.

pub fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

pub fn linear_to_srgb(c: f32) -> f32 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.0031308 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

/// Wrapping separable box blur (running sums: O(n) for any radius).
pub fn blur(src: &[f32], w: usize, h: usize, radius: usize) -> Vec<f32> {
    if radius == 0 || w == 0 || h == 0 {
        return src.to_vec();
    }
    let n = (2 * radius + 1) as f32;
    let mut tmp = vec![0.0; src.len()];
    for y in 0..h {
        let row = &src[y * w..y * w + w];
        let mut s: f32 = (0..=2 * radius)
            .map(|d| row[(d + w * radius - radius) % w])
            .sum();
        for x in 0..w {
            tmp[y * w + x] = s / n;
            s += row[(x + radius + 1) % w] - row[(x + w * (radius + 1) - radius) % w];
        }
    }
    let mut out = vec![0.0; src.len()];
    for x in 0..w {
        let col = |y: usize| tmp[(y % h) * w + x];
        let mut s: f32 = (0..=2 * radius).map(|d| col(d + h * radius - radius)).sum();
        for y in 0..h {
            out[y * w + x] = s / n;
            s += col(y + radius + 1) - col(y + h * (radius + 1) - radius);
        }
    }
    out
}

/// Hue (degrees), saturation and value of an sRGB colour (0..1).
pub fn hsv(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let h = if d <= 1e-6 {
        0.0
    } else if max == r {
        60.0 * ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    let s = if max <= 1e-6 { 0.0 } else { d / max };
    (h, s, max)
}

/// 1 inside `[b, c]`, falling linearly to 0 at `a` and `d`.
fn band(x: f32, a: f32, b: f32, c: f32, d: f32) -> f32 {
    if x <= a || x >= d {
        0.0
    } else if x < b {
        (x - a) / (b - a)
    } else if x <= c {
        1.0
    } else {
        (d - x) / (d - c)
    }
}

/// Hue band that wraps around 360.
fn hue_band(h: f32, a: f32, b: f32, c: f32, d: f32) -> f32 {
    band(h, a, b, c, d)
        .max(band(h + 360.0, a, b, c, d))
        .max(band(h - 360.0, a, b, c, d))
}

// ---------------------------------------------------------------------
// The material set of one texture.

/// Every map of one texture, row-major, `width * height`.
#[derive(Debug, Clone, PartialEq)]
pub struct MaterialSet {
    pub width: u32,
    pub height: u32,
    /// sRGB RGBA8, alpha copied from the colour.
    pub albedo: Vec<u8>,
    /// RGBA8, 128 = 0. Alpha: 255, or on hair texels inside a `hair` box
    /// of materials.txt the direction the strands run in texture space
    /// (`hair_flow`), for strand hair shading.
    pub normal: Vec<u8>,
    pub roughness: Vec<u8>,
    pub metal: Vec<u8>,
    pub ao: Vec<u8>,
    pub height_map: Vec<u8>,
    pub sss: Vec<u8>,
    /// Dominant class per texel (for previews and statistics).
    pub class: Vec<Class>,
}

impl MaterialSet {
    /// Share of texels per class, largest first.
    pub fn class_shares(&self) -> Vec<(Class, f32)> {
        let mut n: HashMap<Class, usize> = HashMap::new();
        for c in &self.class {
            *n.entry(*c).or_default() += 1;
        }
        let total = self.class.len().max(1) as f32;
        let mut v: Vec<(Class, f32)> = n.into_iter().map(|(c, k)| (c, k as f32 / total)).collect();
        v.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.name().cmp(b.0.name())));
        v
    }
}

/// Builds every map for an sRGB RGBA8 colour texture.
pub fn build(
    id: u64,
    width: u32,
    height: u32,
    rgba: &[u8],
    kind: Kind,
    overrides: &Overrides,
) -> MaterialSet {
    let (w, h) = (width as usize, height as usize);
    let n = w * h;
    assert_eq!(rgba.len(), n * 4, "rgba size");
    let px = |i: usize| {
        [
            rgba[i * 4] as f32 / 255.0,
            rgba[i * 4 + 1] as f32 / 255.0,
            rgba[i * 4 + 2] as f32 / 255.0,
        ]
    };
    // Perceptual luminance (sqrt of linear), as derive_maps uses.
    let lum: Vec<f32> = (0..n)
        .map(|i| {
            let [r, g, b] = px(i);
            (0.2126 * srgb_to_linear(r) + 0.7152 * srgb_to_linear(g) + 0.0722 * srgb_to_linear(b))
                .sqrt()
        })
        .collect();
    // Neighbourhood statistics at about 1/64 of the texture (4 texels on a
    // 256 texture, 16 on an upscaled 1024 one).
    let r_local = (w.min(h) / 64).max(1);
    let mean = blur(&lum, w, h, r_local);
    let sq: Vec<f32> = lum.iter().map(|l| l * l).collect();
    let mean_sq = blur(&sq, w, h, r_local);
    let std: Vec<f32> = (0..n)
        .map(|i| (mean_sq[i] - mean[i] * mean[i]).max(0.0).sqrt())
        .collect();
    // Streakiness (wood grain, hair): coherence of the structure tensor.
    let (coherence, flow) = tensor(&lum, w, h, r_local);
    // Strand direction where the paint says little: that of a wider area.
    let wide_flow = if kind == Kind::Character { tensor(&lum, w, h, r_local * 4).1 } else { Vec::new() };

    // Where the skin is, decided per region (not per texel, which left
    // real skin blotchy and marked skin-coloured straps and wraps as skin).
    let skin_mask = if kind == Kind::Character && overrides.marks_skin() {
        skin_regions(w, h, rgba, overrides.skin_zones(id))
    } else {
        Vec::new()
    };

    // Relief and cavities from the existing heuristic (tiles, like the game).
    let derived = derive_maps(width, height, rgba, DeriveOptions::default());

    let mut set = MaterialSet {
        width,
        height,
        albedo: Vec::with_capacity(n * 4),
        normal: Vec::with_capacity(n * 4),
        roughness: Vec::with_capacity(n),
        metal: Vec::with_capacity(n),
        ao: Vec::with_capacity(n),
        height_map: Vec::with_capacity(n),
        sss: Vec::with_capacity(n),
        class: Vec::with_capacity(n),
    };

    // Delighting: the painted-in light is the broad brightness variation.
    // Divide part of it out towards the texture's median brightness.
    let broad = blur(&lum, w, h, (w.min(h) / 20).max(2));
    let mut sorted: Vec<f32> = lum.iter().copied().filter(|v| *v > 0.02).collect();
    sorted.sort_by(f32::total_cmp);
    let median = sorted
        .get(sorted.len() / 2)
        .copied()
        .unwrap_or(0.5)
        .max(0.05);

    let auto = |i: usize| {
        let [r, g, b] = px(i);
        let (hue, sat, val) = hsv(r, g, b);
        match skin_mask.get(i) {
            Some(true) => (Class::Skin, Class::Skin.params()),
            Some(false) => classify_ex(kind, hue, sat, val, std[i], coherence[i], lum[i] - mean[i], false),
            None => classify(kind, hue, sat, val, std[i], coherence[i], lum[i] - mean[i]),
        }
    };
    // Smooth paint that passes for skin, by a vote of the texels around:
    // decided one by one, hair boxes had specks of skin all over the hair.
    let plain: Vec<bool> = if overrides.has_hair(id) {
        let raw: Vec<f32> = (0..n)
            .map(|i| {
                let [r, g, b] = px(i);
                let yes = coherence[i] < 0.3
                    && std[i] < 0.045
                    && (r.max(g).max(b) > 0.12 || skin_mask.get(i) == Some(&true))
                    && matches!(auto(i).0, Class::Skin | Class::Leather | Class::Cloth);
                if yes { 1.0 } else { 0.0 }
            })
            .collect();
        blur(&raw, w, h, (w.min(h) / 40).max(1)).into_iter().map(|v| v > 0.5).collect()
    } else {
        Vec::new()
    };
    // What each texel is made of, and what `soften` may even out: texels told
    // by their colour alone, by how much it says.
    let mut made: Vec<(Class, Params)> = Vec::with_capacity(n);
    let mut hair: Vec<bool> = Vec::with_capacity(n);
    let mut say: Vec<f32> = Vec::with_capacity(n);
    for i in 0..n {
        let [r, g, b] = px(i);
        let (_, _, val) = hsv(r, g, b);
        let (x, y) = (i % w, i / w);
        let (u, v) = ((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32);
        let rule = overrides.at(id, u, v);
        let auto = || auto(i);
        // A hair box marks where the hair is painted: what in it is smooth
        // (forehead, temples, cheeks: no streaks, little detail) keeps its
        // own class, the streaky rest is hair, with the strand direction
        // for strand hair shading. Only skin (or what passes for it: leather,
        // cloth): smooth hair taken for gold or metal shone and had dark
        // smudges. Near-black paint is hair too: its smooth spots were taken
        // for dull cloth. A box with a `strand` direction is hair all over; one
        // with `dark`, all of its dark paint.
        let hair_box = rule.is_some_and(|r| r.class == Class::Hair);
        let skin_in_box = hair_box
            && match rule.and_then(|r| r.dark) {
                Some(dark) => mean[i] >= dark,
                None => rule.is_some_and(|r| r.strand.is_none()) && plain.get(i) == Some(&true),
            };
        let (class, params) = match rule {
            Some(_) if skin_in_box => auto(),
            Some(rule) => {
                let mut p = rule.class.params();
                p.roughness = rule.roughness.unwrap_or(p.roughness);
                p.metal = rule.metal.unwrap_or(p.metal);
                // Cloth and fur marked by hand let no light through at all: how
                // the renderer knows them from dull steel (`pbr_gear`).
                let through = if rule.class == Class::Cloth { 0.0 } else { p.sss };
                p.sss = rule.sss.unwrap_or(through);
                p.relief = rule.relief.unwrap_or(p.relief);
                (rule.class, p)
            }
            None => auto(),
        };
        hair.push(hair_box && !skin_in_box && class == Class::Hair);
        let guessed = (rule.is_none() || skin_in_box) && skin_mask.get(i) != Some(&true);
        say.push(if guessed { 0.05 + 0.95 * band(val, 0.04, 0.14, 2.0, 3.0) } else { 0.0 });
        made.push((class, params));
    }
    if matches!(kind, Kind::Character | Kind::Weapon) {
        let guide: Vec<[f32; 3]> = (0..n).map(px).collect();
        soften(&mut made, &say, &guide, w, h);
    }

    for i in 0..n {
        let [r, g, b] = px(i);
        let (x, y) = (i % w, i / w);
        let (u, v) = ((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32);
        let (class, params) = made[i];

        // Albedo: delit, kept inside the physically plausible range
        // (no pure black, no pure white), metals keep their full colour.
        let k = 0.55 * (1.0 - params.metal * 0.5);
        let gain = (median / broad[i].max(0.03)).powf(k).clamp(0.6, 1.7);
        // Scale as a whole (keeps the hue): no albedo darker than coal
        // or brighter than fresh snow; metals reflect at least 18%.
        let mut lin = [r, g, b].map(|c| srgb_to_linear(c) * gain * gain); // gain is in sqrt-luminance space
        let y = 0.2126 * lin[0] + 0.7152 * lin[1] + 0.0722 * lin[2];
        let lo = if params.metal > 0.5 { 0.18 } else { 0.015 };
        if y < lo {
            // At most four times as strong, the rest as grey: scaled all the
            // way, a trace of blue in black paint became bright blue.
            lin = lin.map(|c| c * (lo / y.max(1e-6)).min(4.0));
            let left = lo - 0.2126 * lin[0] - 0.7152 * lin[1] - 0.0722 * lin[2];
            lin = lin.map(|c| c + left.max(0.0));
        }
        let top = lin[0].max(lin[1]).max(lin[2]);
        if top > 0.9 {
            lin = lin.map(|c| c * 0.9 / top);
        }
        for c in lin {
            set.albedo.push((linear_to_srgb(c) * 255.0 + 0.5) as u8);
        }
        set.albedo.push(rgba[i * 4 + 3]);

        // Relief: scale the derived normal's slope and the height's range.
        let nrm = derived.normal[i];
        let s = params.relief;
        let (nx, ny, nz) = (nrm[0] * s, nrm[1] * s, nrm[2]);
        let len = (nx * nx + ny * ny + nz * nz).sqrt().max(1e-6);
        for c in [nx / len, ny / len, nz / len] {
            set.normal
                .push(((c * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
        }
        // Along the given direction where the paint is too smooth to tell or
        // says something else (borders, lit bands).
        let strand = match overrides.at(id, u, v).and_then(|r| r.strand) {
            Some(s) => {
                let given = s - std::f32::consts::FRAC_PI_2;
                let off = (flow[i] - given + std::f32::consts::FRAC_PI_2).rem_euclid(std::f32::consts::PI) - std::f32::consts::FRAC_PI_2;
                if coherence[i] > 0.6 && off.abs() < 0.35 { given + off } else { given }
            }
            None if coherence[i] < 0.3 => wide_flow.get(i).copied().unwrap_or(flow[i]),
            None => flow[i],
        };
        set.normal.push(if hair[i] { hair_flow(strand, w, h) } else { 255 });
        let hgt = 0.5 + (derived.height_map[i] - 0.5) * s.min(1.5);
        set.height_map.push(unit(hgt));

        // Roughness: class base, rougher in cavities, a little micro
        // variation from fine detail so large surfaces don't look plastic.
        let cavity = 1.0 - derived.ao[i]; // 0..0.6
        let micro = (lum[i] - mean[i]) * -0.6;
        let rough = params.roughness + cavity * 0.35 + micro;
        set.roughness.push(unit(rough.clamp(0.04, 1.0)));
        set.metal.push(unit(params.metal * (1.0 - cavity)));
        set.ao.push(unit(derived.ao[i]));
        set.sss.push(unit(params.sss));
        set.class.push(class);
    }
    // Clean up speckle in the class-driven maps: per-texel classes flicker
    // on noisy textures, so smooth metal and sss a little (roughness keeps
    // its detail).
    let rr = (w.min(h) / 128).max(1);
    for map in [&mut set.metal, &mut set.sss] {
        let f: Vec<f32> = map.iter().map(|v| *v as f32 / 255.0).collect();
        let b = blur(&f, w, h, rr);
        for (d, v) in map.iter_mut().zip(b) {
            *d = unit(v);
        }
    }
    // Eye and teeth marks, exact (after the blur): the renderer reads
    // metal byte 1 / 2 with subsurface 255 as "eye" / "teeth".
    for i in 0..n {
        let mark = match set.class[i] {
            Class::Eye => 1,
            Class::Teeth => 2,
            _ => continue,
        };
        set.metal[i] = mark;
        set.sss[i] = 255;
    }
    set
}

/// Evens out materials guessed texel by texel, on characters and gear.
///
/// One piece of cloth, leather or hair has light and dark paint in it, and
/// near a threshold the guess flips between neighbours: gloss and subsurface
/// maps came out as hard-edged blotches (camouflage) that showed as patches
/// of shine sliding over people. Each parameter becomes a local linear
/// function of the colour (a colour guided filter, He et al.): even within a
/// piece, still changing where the colour does (a gold trim on red cloth).
/// `say` weighs the texels: 0 = given by hand or skin (kept, and not mixed
/// into the others), little for near-black ones, whose hue means nothing.
fn soften(made: &mut [(Class, Params)], say: &[f32], guide: &[[f32; 3]], w: usize, h: usize) {
    const EPS: f32 = 0.09 * 0.09;
    let n = w * h;
    let r = (w.min(h) / 32).max(1);
    let avg = |f: &dyn Fn(usize) -> f32| blur(&(0..n).map(f).collect::<Vec<_>>(), w, h, r);
    let ws: Vec<f32> = avg(&|i| say[i]).into_iter().map(|v| v.max(1e-6)).collect();
    let mean = |f: &dyn Fn(usize) -> f32| -> Vec<f32> {
        avg(&|i| say[i] * f(i)).into_iter().zip(&ws).map(|(v, w)| v / w).collect()
    };
    let mg: [Vec<f32>; 3] = [0, 1, 2].map(|c| mean(&|i| guide[i][c]));
    // Colour covariance: rr rg rb gg gb bb.
    const PAIRS: [(usize, usize); 6] = [(0, 0), (0, 1), (0, 2), (1, 1), (1, 2), (2, 2)];
    let cov: [Vec<f32>; 6] = PAIRS.map(|(a, b)| {
        let m = mean(&|i| guide[i][a] * guide[i][b]);
        (0..n).map(|i| m[i] - mg[a][i] * mg[b][i]).collect()
    });
    let mut run = |get: fn(&Params) -> f32, set: fn(&mut Params, f32)| {
        let p: Vec<f32> = made.iter().map(|m| get(&m.1)).collect();
        let mp = mean(&|i| p[i]);
        let cp: [Vec<f32>; 3] = [0, 1, 2].map(|c| {
            let m = mean(&|i| guide[i][c] * p[i]);
            (0..n).map(|i| m[i] - mg[c][i] * mp[i]).collect()
        });
        // Per window: p = a . colour + b.
        let mut line = [vec![0.0f32; n], vec![0.0; n], vec![0.0; n], vec![0.0; n]];
        for i in 0..n {
            let (xx, xy, xz) = (cov[0][i] + EPS, cov[1][i], cov[2][i]);
            let (yy, yz, zz) = (cov[3][i] + EPS, cov[4][i], cov[5][i] + EPS);
            let (ix, iy, iz) = (yy * zz - yz * yz, xz * yz - xy * zz, xy * yz - xz * yy);
            let det = (xx * ix + xy * iy + xz * iz).max(1e-12);
            let (jy, jz, kz) = (xx * zz - xz * xz, xy * xz - xx * yz, xx * yy - xy * xy);
            let c = [cp[0][i], cp[1][i], cp[2][i]];
            let a = [
                (ix * c[0] + iy * c[1] + iz * c[2]) / det,
                (iy * c[0] + jy * c[1] + jz * c[2]) / det,
                (iz * c[0] + jz * c[1] + kz * c[2]) / det,
            ];
            line[3][i] = mp[i] - a[0] * mg[0][i] - a[1] * mg[1][i] - a[2] * mg[2][i];
            for k in 0..3 {
                line[k][i] = a[k];
            }
        }
        let line = line.map(|l| mean(&|i| l[i]));
        let (lo, hi) = p.iter().fold((f32::MAX, f32::MIN), |(l, h), v| (l.min(*v), h.max(*v)));
        for i in 0..n {
            if say[i] > 0.0 {
                let g = guide[i];
                let v = line[0][i] * g[0] + line[1][i] * g[1] + line[2][i] * g[2] + line[3][i];
                set(&mut made[i].1, v.clamp(lo, hi));
            }
        }
    };
    run(|p| p.roughness, |p, v| p.roughness = v);
    run(|p| p.metal, |p, v| p.metal = v);
    run(|p| p.sss, |p, v| p.sss = v);
    run(|p| p.relief, |p, v| p.relief = v);
}

fn unit(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

/// The strand direction of a hair texel as the normal map's alpha: the
/// angle of the strands in uv space (u right, v down), 0..pi, as 0..254
/// (255 = not hair). `angle` is the gradient direction in texels.
pub fn hair_flow(angle: f32, w: usize, h: usize) -> u8 {
    // Strands run across the gradient; texels to uv (non-square textures).
    let a = angle + std::f32::consts::FRAC_PI_2;
    let (du, dv) = (a.cos() / w as f32, a.sin() / h as f32);
    let mut phi = dv.atan2(du);
    if phi < 0.0 {
        phi += std::f32::consts::PI;
    }
    // Just short of half a turn is as good as 0: side by side, the two ends
    // of the range filter to the angle across them.
    if phi >= std::f32::consts::PI - 0.16 {
        phi = 0.0;
    }
    ((phi / std::f32::consts::PI * 254.0).round() as u32).min(254) as u8
}

/// Coherence (0 = isotropic, 1 = all gradients one way) of the luminance
/// gradients around each texel, and their main direction (radians, in
/// texels, x right, y down).
fn tensor(lum: &[f32], w: usize, h: usize, radius: usize) -> (Vec<f32>, Vec<f32>) {
    let at = |x: isize, y: isize| {
        lum[(y.rem_euclid(h as isize) as usize) * w + x.rem_euclid(w as isize) as usize]
    };
    let n = w * h;
    let (mut xx, mut yy, mut xy) = (vec![0.0; n], vec![0.0; n], vec![0.0; n]);
    for y in 0..h as isize {
        for x in 0..w as isize {
            let gx = at(x + 1, y) - at(x - 1, y);
            let gy = at(x, y + 1) - at(x, y - 1);
            let i = y as usize * w + x as usize;
            xx[i] = gx * gx;
            yy[i] = gy * gy;
            xy[i] = gx * gy;
        }
    }
    let (xx, yy, xy) = (
        blur(&xx, w, h, radius),
        blur(&yy, w, h, radius),
        blur(&xy, w, h, radius),
    );
    let coh = (0..n)
        .map(|i| {
            let tr = xx[i] + yy[i];
            if tr < 1e-6 {
                return 0.0;
            }
            (((xx[i] - yy[i]).powi(2) + 4.0 * xy[i] * xy[i]).sqrt() / tr).clamp(0.0, 1.0)
        })
        .collect();
    let dir = (0..n).map(|i| 0.5 * (2.0 * xy[i]).atan2(xx[i] - yy[i])).collect();
    (coh, dir)
}

/// Fuzzy class weights for one texel; returns the dominant class and the
/// weight-blended parameters.
///
/// `std`: luminance spread around the texel (texture busyness), `coh`:
/// streakiness, `glint`: how much brighter than its surroundings it is
/// (painted highlights on metal).
pub fn classify(
    kind: Kind,
    hue: f32,
    sat: f32,
    val: f32,
    std: f32,
    coh: f32,
    glint: f32,
) -> (Class, Params) {
    classify_ex(kind, hue, sat, val, std, coh, glint, true)
}

/// The skin of a character texture as whole regions (true = skin).
///
/// Telling skin from skin-coloured gear (wraps, straps, leather) by colour
/// alone failed: texel by texel it left real skin blotchy (dark painted
/// shading dropped out) and marked striped arm wraps as skin, which then
/// glowed red under subsurface scattering and sparkled under sweat. So
/// where the skin may be is marked by hand (`= skinzone` boxes in
/// materials.txt, drawn round each face, body and hand patch of the
/// atlas); no box, no skin. Inside the boxes skin is anything skin-toned
/// (warm, not grey, not black). Most textures also say it in their alpha:
/// skin carries a grey copy of its brightness (the PS2's shine mask), gear
/// opaque white; in a box that is mostly grey alpha, white-alpha texels
/// are not skin. The answer is then cleaned up as regions: a majority vote
/// over about 1/96 of the texture (drops specks, fills blotches) and a
/// closing (fills holes such as shading painted dark), kept inside the
/// boxes, so a skin area is skin all over.
pub fn skin_regions(w: usize, h: usize, rgba: &[u8], zones: &[[f32; 4]]) -> Vec<bool> {
    let n = w * h;
    let inside = |i: usize| {
        let (u, v) = (((i % w) as f32 + 0.5) / w as f32, ((i / w) as f32 + 0.5) / h as f32);
        zones.iter().any(|r| u >= r[0] && u < r[2] && v >= r[1] && v < r[3])
    };
    if zones.is_empty() {
        return vec![false; n];
    }
    let grey_alpha = |i: usize| (6..=245).contains(&rgba[i * 4 + 3]);
    let zone: Vec<bool> = (0..n).map(inside).collect();
    // Whether the alpha marks skin, box by box (some faces have plain
    // white alpha while the rest of their texture uses the grey mask).
    let by_alpha: Vec<bool> = zones
        .iter()
        .map(|r| {
            let (x0, x1) = ((r[0] * w as f32) as usize, ((r[2] * w as f32) as usize).min(w));
            let (y0, y1) = ((r[1] * h as f32) as usize, ((r[3] * h as f32) as usize).min(h));
            let (mut grey, mut all) = (0usize, 0usize);
            for y in y0..y1 {
                for x in x0..x1 {
                    all += 1;
                    grey += grey_alpha(y * w + x) as usize;
                }
            }
            grey * 10 > all * 3
        })
        .collect();
    let alpha_says_gear = |i: usize| {
        let (u, v) = (((i % w) as f32 + 0.5) / w as f32, ((i / w) as f32 + 0.5) / h as f32);
        rgba[i * 4 + 3] > 245
            && zones
                .iter()
                .zip(&by_alpha)
                .any(|(r, &a)| a && u >= r[0] && u < r[2] && v >= r[1] && v < r[3])
    };
    let raw: Vec<f32> = (0..n)
        .map(|i| {
            let px = |k: usize| rgba[i * 4 + k] as f32 / 255.0;
            let (hue, sat, val) = hsv(px(0), px(1), px(2));
            let tone = hue_band(hue, -25.0, -15.0, 50.0, 65.0) * band(sat, 0.06, 0.12, 1.0, 1.01) * band(val, 0.02, 0.04, 0.97, 1.01);
            let yes = zone[i] && tone > 0.5 && !alpha_says_gear(i);
            if yes { 1.0 } else { 0.0 }
        })
        .collect();
    let r = (w.min(h) / 96).max(1);
    let vote: Vec<f32> = blur(&raw, w, h, r).into_iter().map(|v| if v > 0.5 { 1.0 } else { 0.0 }).collect();
    let rc = (w.min(h) / 64).max(1);
    let grown: Vec<f32> = blur(&vote, w, h, rc).into_iter().map(|v| if v > 0.02 { 1.0 } else { 0.0 }).collect();
    blur(&grown, w, h, rc).into_iter().zip(zone).map(|(v, z)| z && v > 0.98).collect()
}

/// `classify`, with skin left out when `allow_skin` is false (the texel
/// is outside the texture's skin regions).
#[allow(clippy::too_many_arguments)]
pub fn classify_ex(
    kind: Kind,
    hue: f32,
    sat: f32,
    val: f32,
    std: f32,
    coh: f32,
    glint: f32,
    allow_skin: bool,
) -> (Class, Params) {
    use Class::*;
    // Thresholds measured on the player's textures (std of sqrt
    // luminance over ~1/64 of the texture): skin ~0.02-0.03, straps and
    // belts ~0.05, fur/hair streaky.
    let smooth = band(std, -1.0, 0.0, 0.03, 0.06);
    let busy = band(std, 0.025, 0.05, 1.0, 2.0);
    let streaky = band(coh, 0.2, 0.45, 1.0, 2.0);
    let warm = hue_band(hue, -5.0, 8.0, 34.0, 45.0);
    let yellow = hue_band(hue, 25.0, 35.0, 55.0, 70.0);
    let green = hue_band(hue, 60.0, 80.0, 160.0, 185.0);
    let grey = band(sat, -1.0, 0.0, 0.1, 0.2);
    let dark = band(val, -1.0, 0.0, 0.07, 0.13);
    let w = |c: Class| -> f32 {
        let raw = match c {
            // PS2 skin is painted dark and saturated (v 0.1-0.4, s 0.55-0.95).
            Skin => {
                warm * band(sat, 0.25, 0.4, 1.0, 1.01)
                    * band(val, 0.05, 0.12, 0.75, 0.9)
                    * smooth
                    * (1.0 - 0.7 * streaky)
            }
            Hair => dark * streaky,
            Cloth => 0.25 + 0.3 * busy * (1.0 - streaky) + 0.3 * dark * (1.0 - streaky),
            Leather => {
                warm * band(sat, 0.1, 0.25, 1.0, 1.01)
                    * band(val, 0.02, 0.05, 0.4, 0.55)
                    * (0.15 + busy)
            }
            Metal => {
                grey * band(val, 0.2, 0.35, 1.0, 1.01)
                    * (0.3 + busy + band(glint, 0.02, 0.08, 1.0, 2.0))
            }
            Gold => {
                yellow
                    * band(sat, 0.3, 0.45, 1.0, 1.01)
                    * band(val, 0.3, 0.45, 1.0, 1.01)
                    * (0.4 + busy + band(glint, 0.02, 0.08, 1.0, 2.0))
            }
            Wood => {
                warm * band(sat, 0.2, 0.3, 0.85, 0.95)
                    * band(val, 0.08, 0.15, 0.6, 0.75)
                    * (0.1 + streaky)
            }
            Stone => grey * band(val, 0.15, 0.25, 0.7, 0.85) * (0.4 + busy),
            Marble => band(sat, -1.0, 0.0, 0.08, 0.15) * band(val, 0.6, 0.72, 1.0, 1.01) * smooth,
            Sand => {
                yellow.max(warm)
                    * band(sat, 0.12, 0.2, 0.5, 0.62)
                    * band(val, 0.38, 0.5, 0.95, 1.01)
                    * (0.5 + 0.5 * smooth)
            }
            Foliage => green * band(sat, 0.15, 0.25, 1.0, 1.01),
            Plaster => {
                band(sat, 0.0, 0.05, 0.3, 0.45) * band(val, 0.4, 0.55, 0.95, 1.01) * smooth * 0.8
            }
            // Hand boxes only.
            Eye | Teeth => 0.0,
        };
        if c == Skin && !allow_skin {
            return 0.0;
        }
        raw * kind.prior(c)
    };
    let mut best = (Cloth, -1.0f32);
    let mut total = 0.0;
    let mut acc = Params {
        roughness: 0.0,
        metal: 0.0,
        sss: 0.0,
        relief: 0.0,
    };
    for c in Class::ALL {
        let wt = w(c).max(0.0);
        // Sharpen: the strongest class dominates the blend.
        let wt2 = wt * wt * wt;
        if wt > best.1 {
            best = (c, wt);
        }
        let p = c.params();
        acc.roughness += p.roughness * wt2;
        acc.metal += p.metal * wt2;
        acc.sss += p.sss * wt2;
        acc.relief += p.relief * wt2;
        total += wt2;
    }
    if total <= 1e-9 {
        return (best.0, best.0.params());
    }
    acc.roughness /= total;
    acc.metal /= total;
    acc.sss /= total;
    acc.relief /= total;
    (best.0, acc)
}

// ---------------------------------------------------------------------
// Files.

pub fn read_png_rgba(path: &Path) -> Result<(u32, u32, Vec<u8>), String> {
    let f = fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut dec = png::Decoder::new(std::io::BufReader::new(f));
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut r = dec
        .read_info()
        .map_err(|e| format!("{}: {e}", path.display()))?;
    let mut buf = vec![0; r.output_buffer_size().ok_or("png too large")?];
    let info = r
        .next_frame(&mut buf)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    let px = (info.width * info.height) as usize;
    let rgba = match info.color_type {
        png::ColorType::Rgba => buf[..px * 4].to_vec(),
        png::ColorType::Rgb => buf[..px * 3]
            .chunks_exact(3)
            .flat_map(|p| [p[0], p[1], p[2], 255])
            .collect(),
        png::ColorType::GrayscaleAlpha => buf[..px * 2]
            .chunks_exact(2)
            .flat_map(|p| [p[0], p[0], p[0], p[1]])
            .collect(),
        png::ColorType::Grayscale => buf[..px].iter().flat_map(|&g| [g, g, g, 255]).collect(),
        png::ColorType::Indexed => {
            return Err(format!("{}: unexpected palette PNG", path.display()))
        }
    };
    Ok((info.width, info.height, rgba))
}

pub fn write_png(
    path: &Path,
    w: u32,
    h: u32,
    color: png::ColorType,
    data: &[u8],
) -> Result<(), String> {
    let f = fs::File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut enc = png::Encoder::new(BufWriter::new(f), w, h);
    enc.set_color(color);
    enc.set_depth(png::BitDepth::Eight);
    enc.set_compression(png::Compression::Fast);
    let mut wr = enc.write_header().map_err(|e| e.to_string())?;
    wr.write_image_data(data).map_err(|e| e.to_string())
}

/// Map suffixes this tool writes, in writing order; `_albedo` last marks a
/// texture done.
pub const SUFFIXES: [&str; 7] = [
    "_normal",
    "_roughness",
    "_metal",
    "_ao",
    "_height",
    "_sss",
    "_albedo",
];

/// Writes every map as `<dir>/<stem><suffix>.png` (`_albedo` last).
pub fn write_set(dir: &Path, stem: &str, set: &MaterialSet) -> Result<(), String> {
    use png::ColorType::{Grayscale, Rgba};
    fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let (w, h) = (set.width, set.height);
    let p = |s: &str| dir.join(format!("{stem}{s}.png"));
    write_png(&p("_normal"), w, h, Rgba, &set.normal)?;
    write_png(&p("_roughness"), w, h, Grayscale, &set.roughness)?;
    write_png(&p("_metal"), w, h, Grayscale, &set.metal)?;
    write_png(&p("_ao"), w, h, Grayscale, &set.ao)?;
    write_png(&p("_height"), w, h, Grayscale, &set.height_map)?;
    write_png(&p("_sss"), w, h, Grayscale, &set.sss)?;
    write_png(&p("_albedo"), w, h, Rgba, &set.albedo)
}

/// Halves an RGBA8 image (2x2 box, colour in linear light, alpha plain)
/// until it is at most `max` wide and high. `max == 0` keeps it.
pub fn shrink_to(w: u32, h: u32, rgba: Vec<u8>, max: u32) -> (u32, u32, Vec<u8>) {
    let (mut w, mut h, mut img) = (w, h, rgba);
    while max > 0 && (w > max || h > max) && w >= 2 && h >= 2 {
        let (nw, nh) = (w / 2, h / 2);
        let mut out = Vec::with_capacity((nw * nh * 4) as usize);
        for y in 0..nh {
            for x in 0..nw {
                let at = |dx: u32, dy: u32, c: usize| {
                    img[(((2 * y + dy) * w + 2 * x + dx) * 4) as usize + c] as f32 / 255.0
                };
                for c in 0..4 {
                    let v = if c < 3 {
                        linear_to_srgb(
                            (0..4)
                                .map(|k| srgb_to_linear(at(k & 1, k >> 1, c)))
                                .sum::<f32>()
                                / 4.0,
                        )
                    } else {
                        (0..4).map(|k| at(k & 1, k >> 1, c)).sum::<f32>() / 4.0
                    };
                    out.push((v * 255.0 + 0.5) as u8);
                }
            }
        }
        (w, h, img) = (nw, nh, out);
    }
    (w, h, img)
}

/// One row of the extractor's `index.csv` that matters here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub id: u64,
    pub folder: String,
}

/// Reads `extracted/textures/index.csv` (first row per id wins).
pub fn read_index(csv: &str) -> Vec<Entry> {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for line in csv.lines().skip(1) {
        let mut f = line.split(',');
        let (Some(id), Some(folder)) = (f.next().and_then(id_of), f.next()) else {
            continue;
        };
        if seen.insert(id) {
            out.push(Entry {
                id,
                folder: folder.to_string(),
            });
        }
    }
    out
}

/// The texture's colour PNG: the enhanced (upscaled) one if there is one,
/// else the remastered one (`remastered-textures` beside it: the game draws
/// that for the weapons and armour the enhanced set lacks), else the
/// extracted original.
pub fn colour_source(e: &Entry, extracted: &Path, enhanced: Option<&Path>) -> PathBuf {
    let name = format!("{:016x}.png", e.id);
    if let Some(dir) = enhanced {
        let remastered = dir.parent().and_then(Path::parent).map(|m| m.join("remastered-textures").join("textures"));
        for dir in [Some(dir), remastered.as_deref()].into_iter().flatten() {
            let p = dir.join(&name);
            if p.is_file() {
                return p;
            }
        }
    }
    extracted.join(&e.folder).join(name)
}

// ---------------------------------------------------------------------
// Preview: a lit picture of the material, no game needed.

/// Shades the material under a key light from the upper left plus a soft
/// sky, with a crude wrapped-diffuse term for subsurface. Returns RGB8.
pub fn preview_lit(set: &MaterialSet, light_dir: [f32; 3]) -> Vec<u8> {
    use sor_native::pbr::{brdf, normalize};
    let n = (set.width * set.height) as usize;
    let l = normalize(light_dir);
    let v = [0.0, 0.0, 1.0];
    let mut out = Vec::with_capacity(n * 3);
    for i in 0..n {
        let alb = [0, 1, 2].map(|c| srgb_to_linear(set.albedo[i * 4 + c] as f32 / 255.0));
        let nt = [0, 1, 2].map(|c| set.normal[i * 4 + c] as f32 / 255.0 * 2.0 - 1.0);
        let nn = normalize(nt);
        let rough = set.roughness[i] as f32 / 255.0;
        let metal = set.metal[i] as f32 / 255.0;
        let ao = set.ao[i] as f32 / 255.0;
        let sss = set.sss[i] as f32 / 255.0;
        let direct = brdf(nn, v, l, alb, rough.max(0.05), metal);
        let ndl = nn[0] * l[0] + nn[1] * l[1] + nn[2] * l[2];
        // Wrapped diffuse (light bleeding past the terminator), reddened.
        let wrap = ((ndl + 0.5) / 1.5).max(0.0) - ndl.max(0.0);
        let sss_tint = [1.0, 0.35, 0.2];
        let ambient = 0.25 * ao * (1.0 - metal * 0.7);
        for c in 0..3 {
            let s = 2.0 * (direct[c] * 3.0)
                + 2.0 * alb[c] * (ambient + sss * wrap * sss_tint[c] * 0.8)
                + if metal > 0.0 {
                    alb[c] * 0.15 * metal * ao
                } else {
                    0.0
                };
            out.push((linear_to_srgb(s) * 255.0 + 0.5) as u8);
        }
    }
    out
}

/// RGB8 picture of the dominant class of each texel.
pub fn preview_classes(set: &MaterialSet) -> Vec<u8> {
    set.class.iter().flat_map(|c| c.swatch()).collect()
}

#[cfg(test)]
mod tests {
    /// A hair box with a `strand` direction is hair all over and runs that
    /// way, whatever is painted; without one, smooth parts stay skin.
    #[test]
    fn strand_boxes_are_all_hair() {
        let (w, h) = (32, 32);
        let rgba: Vec<u8> = (0..w * h).flat_map(|_| [200, 150, 110, 255]).collect();
        let o = Overrides::parse("0000000000000007 = hair strand=90").unwrap();
        let m = build(7, w, h, &rgba, Kind::Character, &o);
        assert!(m.class.iter().all(|c| *c == Class::Hair));
        assert!(m.normal.chunks_exact(4).all(|t| t[3] == 127), "{:?}", &m.normal[..8]);
        assert!(m.metal.iter().all(|v| *v == 0));
        let o = Overrides::parse("0000000000000007 = hair").unwrap();
        let m = build(7, w, h, &rgba, Kind::Character, &o);
        assert!(m.class.iter().all(|c| *c != Class::Hair));
    }

    /// A hair box with `dark` is hair where the paint is dark, skin elsewhere.
    #[test]
    fn dark_hair_boxes_leave_the_skin() {
        let (w, h) = (32u32, 32u32);
        let rgba: Vec<u8> =
            (0..w * h).flat_map(|i| if i % w < 16 { [10, 7, 6, 255] } else { [200, 150, 120, 255] }).collect();
        let o = Overrides::parse("0000000000000007 = hair dark=0.15").unwrap();
        let m = build(7, w, h, &rgba, Kind::Character, &o);
        assert_eq!(m.class[5 * w as usize + 4], Class::Hair);
        assert_ne!(m.class[5 * w as usize + 28], Class::Hair);
    }

    #[test]
    fn hair_flow_runs_across_the_stripes() {
        // Vertical stripes: luminance changes along x, strands run along v.
        let (w, h) = (64, 64);
        let lum: Vec<f32> = (0..w * h).map(|i| if (i % w) / 2 % 2 == 0 { 0.2 } else { 0.8 }).collect();
        let (coh, dir) = tensor(&lum, w, h, 2);
        let i = 32 * w + 32;
        assert!(coh[i] > 0.9, "{}", coh[i]);
        let f = hair_flow(dir[i], w, h);
        assert!((f as i32 - 127).abs() <= 2, "{f}");
        // Horizontal stripes: strands along u (0 or pi).
        let lum: Vec<f32> = (0..w * h).map(|i| if (i / w) / 2 % 2 == 0 { 0.2 } else { 0.8 }).collect();
        let (_, dir) = tensor(&lum, w, h, 2);
        let f = hair_flow(dir[i], w, h);
        assert!(f <= 2 || f >= 252, "{f}");
    }

    use super::*;

    #[test]
    fn skin_only_inside_skinzones() {
        let o = Overrides::parse("0123456789abcdef 0 0 0.5 1 = skinzone\n").unwrap();
        let id = 0x0123456789abcdef;
        assert_eq!(o.skin_zones(id), &[[0.0, 0.0, 0.5, 1.0]]);
        assert!(o.marks_skin() && o.has(id));
        // A skin-toned texture with plain white alpha: skin fills the box
        // whole (shading painted dark included), nothing outside it.
        let (w, h) = (64, 64);
        let mut rgba = Vec::new();
        for i in 0..w * h {
            let dark = (i % 7) == 0;
            rgba.extend_from_slice(if dark { &[60, 35, 25, 255] } else { &[180, 120, 90, 255] });
        }
        let m = skin_regions(w, h, &rgba, o.skin_zones(id));
        for y in 0..h {
            for x in 0..w {
                assert_eq!(m[y * w + x], x < w / 2, "texel {x},{y}");
            }
        }
        // Grey sky-blue: never skin.
        let blue: Vec<u8> = (0..w * h).flat_map(|_| [60u8, 90, 200, 255]).collect();
        assert!(skin_regions(w, h, &blue, o.skin_zones(id)).iter().all(|&s| !s));
        // No boxes: no skin.
        assert!(skin_regions(w, h, &rgba, &[]).iter().all(|&s| !s));
    }

    /// Dark leather whose paint sits right at the line between two classes
    /// comes out even, and a gold trim beside it keeps its own shine.
    #[test]
    fn one_piece_has_one_gloss() {
        let (w, h) = (128u32, 128u32);
        let px = |x: u32, y: u32| -> [u8; 4] {
            if x >= 96 {
                return [200, 160, 60, 255];
            }
            // Soft light and dark, 5% to 16% value.
            let k = ((x as f32 * 0.21).sin() * (y as f32 * 0.17).cos() + 1.0) * 0.5;
            let v = 13.0 + 28.0 * k;
            [v as u8, (v * 0.72) as u8, (v * 0.5) as u8, 255]
        };
        let rgba: Vec<u8> = (0..h).flat_map(|y| (0..w).flat_map(move |x| px(x, y))).collect();
        let s = build(9, w, h, &rgba, Kind::Character, &Overrides::default());
        let at = |x: u32, y: u32| s.roughness[(y * w + x) as usize] as i32;
        let mut step = 0;
        for y in 0..h {
            for x in 9..80 {
                step = step.max((at(x, y) - at(x + 1, y)).abs());
            }
        }
        assert!(step <= 8, "a hard edge in one piece: {step}");
        let metal = |x: u32| (0..h).map(|y| s.metal[(y * w + x) as usize] as u32).sum::<u32>() / h;
        assert!(metal(112) > 150 && metal(50) < 40, "trim {} leather {}", metal(112), metal(50));
    }

    #[test]
    fn blur_matches_naive() {
        let (w, h) = (7, 5);
        let src: Vec<f32> = (0..w * h).map(|i| ((i * 37) % 11) as f32).collect();
        let fast = blur(&src, w, h, 2);
        for y in 0..h {
            for x in 0..w {
                let mut s = 0.0;
                for dy in -2i32..=2 {
                    for dx in -2i32..=2 {
                        let xx = (x as i32 + dx).rem_euclid(w as i32) as usize;
                        let yy = (y as i32 + dy).rem_euclid(h as i32) as usize;
                        s += src[yy * w + xx];
                    }
                }
                assert!((fast[y * w + x] - s / 25.0).abs() < 1e-4);
            }
        }
    }

    #[test]
    fn overrides_parse_and_pick_last() {
        let o = Overrides::parse(
            "# c\nb5aef9ee3e3a415f = leather\nb5aef9ee3e3a415f 0 0 0.5 0.5 = skin sss=0.7\n",
        )
        .unwrap();
        let id = 0xb5aef9ee3e3a415f;
        assert_eq!(o.at(id, 0.2, 0.2).unwrap().class, Class::Skin);
        assert_eq!(o.at(id, 0.2, 0.2).unwrap().sss, Some(0.7));
        assert_eq!(o.at(id, 0.7, 0.2).unwrap().class, Class::Leather);
        assert!(o.at(1, 0.5, 0.5).is_none());
        assert!(Overrides::parse("zz = skin").is_err());
        assert!(Overrides::parse("b5aef9ee3e3a415f 0 0 1 = skin").is_err());
        assert!(Overrides::parse("b5aef9ee3e3a415f = rubber").is_err());
    }

    #[test]
    fn classes_by_colour() {
        // Smooth warm mid tone on a character: skin.
        let (h, s, v) = hsv(0.80, 0.58, 0.45);
        assert_eq!(
            classify(Kind::Character, h, s, v, 0.01, 0.1, 0.0).0,
            Class::Skin
        );
        // Busy grey with highlights on a weapon: metal.
        let (h, s, v) = hsv(0.6, 0.62, 0.65);
        assert_eq!(
            classify(Kind::Weapon, h, s, v, 0.1, 0.2, 0.1).0,
            Class::Metal
        );
        // Green on a level: foliage.
        let (h, s, v) = hsv(0.2, 0.5, 0.15);
        assert_eq!(
            classify(Kind::Level, h, s, v, 0.05, 0.2, 0.0).0,
            Class::Foliage
        );
        // Pale smooth yellow on a level: sand.
        let (h, s, v) = hsv(0.85, 0.75, 0.55);
        assert_eq!(
            classify(Kind::Level, h, s, v, 0.02, 0.1, 0.0).0,
            Class::Sand
        );
        // Metal is metallic, skin scatters.
        assert_eq!(Class::Metal.params().metal, 1.0);
        assert!(Class::Skin.params().sss > 0.9);
    }

    #[test]
    fn build_is_deterministic_and_sized() {
        let (w, h) = (32u32, 16u32);
        let rgba: Vec<u8> = (0..w * h)
            .flat_map(|i| [(i * 7 % 255) as u8, 120, 80, 255])
            .collect();
        let a = build(7, w, h, &rgba, Kind::Character, &Overrides::default());
        let b = build(7, w, h, &rgba, Kind::Character, &Overrides::default());
        assert_eq!(a, b);
        let n = (w * h) as usize;
        assert_eq!(a.albedo.len(), n * 4);
        assert_eq!(a.normal.len(), n * 4);
        for m in [&a.roughness, &a.metal, &a.ao, &a.height_map, &a.sss] {
            assert_eq!(m.len(), n);
        }
        // Alpha survives.
        assert!(a.albedo.chunks_exact(4).all(|p| p[3] == 255));
    }

    #[test]
    fn override_forces_class_everywhere_in_box() {
        let (w, h) = (16u32, 16u32);
        let rgba: Vec<u8> = (0..w * h).flat_map(|_| [40, 200, 40, 255]).collect();
        let o = Overrides::parse("0000000000000007 0 0 0.5 1 = gold").unwrap();
        let s = build(7, w, h, &rgba, Kind::Level, &o);
        for y in 0..h as usize {
            for x in 0..w as usize {
                let c = s.class[y * w as usize + x];
                if x < 8 {
                    assert_eq!(c, Class::Gold);
                } else {
                    assert_eq!(c, Class::Foliage);
                }
            }
        }
    }

    #[test]
    fn shrink_halves_until_it_fits() {
        let img: Vec<u8> = (0..16 * 8)
            .flat_map(|i| [255, 0, (i % 2 * 255) as u8, 255])
            .collect();
        let (w, h, out) = shrink_to(16, 8, img.clone(), 4);
        assert_eq!((w, h, out.len()), (4, 2, 32));
        assert_eq!(&out[..4], &[255, 0, 188, 255]); // linear-light average of 0 and 255
        assert_eq!(shrink_to(16, 8, img.clone(), 0).2, img);
        assert_eq!(shrink_to(16, 8, img.clone(), 16).2, img);
    }

    #[test]
    fn index_first_row_wins() {
        let csv = "id,folder,width\n00000000000000aa,player/pl0000,256\n00000000000000aa,levels/x,256\nzz,ui,1\n00000000000000bb,ui,64\n";
        let v = read_index(csv);
        assert_eq!(
            v,
            vec![
                Entry {
                    id: 0xaa,
                    folder: "player/pl0000".into()
                },
                Entry {
                    id: 0xbb,
                    folder: "ui".into()
                }
            ]
        );
    }
}
