//! The scene list (`scenes.ini`).
//!
//! ```ini
//! [suite]
//! native = all:native        ; SOR_NATIVE for the native run
//! threshold = 8              ; picture limits (native-diff), per scene too
//! max_over_pct = 0.5
//! min_psnr = 35
//!
//! [arena-fight]
//! what = Arena fight, mid-combo (user's F5 save)
//! snapshot = snapshots/arena-fight.sorsnap
//! frames = 240
//! shots = 1, 60, 120, 239
//! ```
//!
//! A scene starts one of three ways: `snapshot = FILE` (a reforged F5
//! `.sorsnap`, or a bare machine snapshot from `sor-boot --snap-out`,
//! optionally gzipped), `start = AREA[:DOOR[:SCENE]]` (the debug tools'
//! start, hex area, reached by the new-game presses), or a plain boot with
//! presses. Frame numbers (`frames`, `shots`, presses, `warp`) count from
//! the scene's start: frame 0 is the first frame after the restore, or the
//! first frame of the boot.
//!
//! Other keys: `presses = FILE[@N]` (`--press F:HEX` / `--stick F:LEN:LX:LY`
//! tokens, as the boot recipes use; `@N` shifts them N frames earlier, for
//! a scene captured at frame N of that boot), `press = F:HEX ...`, `stick = ...`,
//! `every = K` with `from = F` instead of `shots`, `warp = F:AREA[:DOOR]`,
//! `god = true`, `skip_events = false`, `pc_boot = true|false` (default:
//! true for snapshots), `disc = full` (needs the real ISO; skipped on the
//! partial cloud disc), `native = SPEC`, `display = WxH`, `ignore = X,Y,W,H`,
//! `source = true` (a long boot kept only to `--capture` scenes from; not
//! run by the suite), `effects = lens_flare,...` (screen effects on in both
//! runs), `smooth = true` (smooth textures; off by default so the two paths are
//! compared texel for texel), `force_fx = refract,mask,spec2,semi15,fade`
//! (model effects the retail game never uses, forced onto parts 0-3 of
//! every character in both runs, to test their native versions).
//!
//! A `.sorsnap` dropped into `snapshots/` that no section names is a scene
//! of its own (named after the file; 240 frames, shots 10, 60, 120, 239;
//! full disc), so adding a moment is copying an F5 save in.

use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default)]
pub struct Limits {
    pub threshold: Option<u8>,
    pub max_over_pct: Option<f64>,
    pub min_psnr: Option<f64>,
    pub ignore: Vec<[u32; 4]>,
}

impl Limits {
    fn merged(&self, over: &Limits) -> Limits {
        Limits {
            threshold: over.threshold.or(self.threshold),
            max_over_pct: over.max_over_pct.or(self.max_over_pct),
            min_psnr: over.min_psnr.or(self.min_psnr),
            ignore: if over.ignore.is_empty() { self.ignore.clone() } else { over.ignore.clone() },
        }
    }

    pub fn to_diff(&self) -> native_diff::Limits {
        let d = native_diff::Limits::default();
        native_diff::Limits {
            threshold: self.threshold.unwrap_or(d.threshold),
            max_over_pct: self.max_over_pct.unwrap_or(d.max_over_pct),
            min_psnr: self.min_psnr.unwrap_or(d.min_psnr),
            alpha: false,
            ignore: self.ignore.clone(),
        }
    }
}

#[derive(Debug, Clone)]
pub enum Start {
    Boot,
    Snapshot(PathBuf),
    Debug(String),
}

#[derive(Debug, Clone)]
pub struct Scene {
    pub name: String,
    pub what: String,
    pub start: Start,
    pub frames: u64,
    pub shots: Vec<u64>,
    pub presses: Vec<(u64, u16)>,
    pub sticks: Vec<(u64, u64, u8, u8)>,
    pub warps: Vec<(u64, String)>,
    pub god: bool,
    pub skip_events: bool,
    pub pc_boot: bool,
    pub full_disc: bool,
    pub native: String,
    pub display: Option<(u32, u32)>,
    pub smooth: bool,
    /// The renderer's screen-effect switches turned on (`effects = a,b`,
    /// `sor_render::effects::Effect` names, `all` or `off`, plus `modern`
    /// for the PC post chain in place of the game's own; default `all`:
    /// with an effect off only the native run can remove it, so the two
    /// runs would differ by design).
    pub effects: Vec<String>,
    /// Model effects forced onto the characters in both runs (`force_fx =
    /// refract,mask,spec2,semi15,fade`; sor-machine fxforce). The retail
    /// game never turns these on: the scene tests their native versions.
    pub force_fx: String,
    pub limits: Limits,
    /// Only a source for `--capture` (a long boot): not run by the suite.
    pub source: bool,
}

pub struct Suite {
    pub dir: PathBuf,
    pub scenes: Vec<Scene>,
}

fn parse_list(v: &str) -> Vec<String> {
    v.split([',', ' ', '\t']).map(str::trim).filter(|s| !s.is_empty()).map(String::from).collect()
}

fn parse_press(v: &str) -> Result<(u64, u16), String> {
    let (f, b) = v.split_once(':').ok_or(format!("press `{v}`: FRAME:HEX"))?;
    Ok((f.parse().map_err(|_| format!("press `{v}`"))?, u16::from_str_radix(b, 16).map_err(|_| format!("press `{v}`"))?))
}

fn parse_stick(v: &str) -> Result<(u64, u64, u8, u8), String> {
    let p: Vec<&str> = v.split(':').collect();
    let e = || format!("stick `{v}`: FRAME:LEN:LX:LY");
    if p.len() != 4 {
        return Err(e());
    }
    Ok((
        p[0].parse().map_err(|_| e())?,
        p[1].parse().map_err(|_| e())?,
        u8::from_str_radix(p[2], 16).map_err(|_| e())?,
        u8::from_str_radix(p[3], 16).map_err(|_| e())?,
    ))
}

/// Reads `--press F:B` / `--stick ...` tokens (a boot recipe file), with
/// `shift` frames taken off each (those before it dropped): a scene
/// captured at frame N of a boot reuses the boot's presses with `@N`.
fn read_tokens(path: &Path, shift: u64, s: &mut Scene) -> Result<(), String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut it = text.split_whitespace();
    while let Some(t) = it.next() {
        match t {
            "--press" => {
                let (f, b) = parse_press(it.next().unwrap_or(""))?;
                if f >= shift {
                    s.presses.push((f - shift, b));
                }
            }
            "--stick" => {
                let (f, n, x, y) = parse_stick(it.next().unwrap_or(""))?;
                if f + n > shift {
                    let from = f.max(shift);
                    s.sticks.push((from - shift, f + n - from, x, y));
                }
            }
            "--skip-events" => s.skip_events = true,
            o => return Err(format!("{}: unknown token `{o}`", path.display())),
        }
    }
    Ok(())
}

fn bool_of(v: &str) -> bool {
    matches!(v.to_ascii_lowercase().as_str(), "1" | "true" | "yes" | "on")
}

impl Suite {
    pub fn load(file: &Path) -> Result<Suite, String> {
        let text = std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
        let dir = file.parent().unwrap_or(Path::new(".")).to_path_buf();
        let mut sections: Vec<(String, Vec<(String, String)>)> = Vec::new();
        for (n, line) in text.lines().enumerate() {
            let line = line.split([';', '#']).next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                sections.push((name.trim().to_string(), Vec::new()));
                continue;
            }
            let (k, v) = line.split_once('=').ok_or(format!("{}:{}: expected key = value", file.display(), n + 1))?;
            let sec = sections.last_mut().ok_or(format!("{}:{}: key before any [section]", file.display(), n + 1))?;
            sec.1.push((k.trim().to_ascii_lowercase(), v.trim().to_string()));
        }
        let mut native = "all:native".to_string();
        let mut base = Limits::default();
        let mut smooth = false;
        let mut scenes = Vec::new();
        for (name, kv) in &sections {
            let mut lim = Limits::default();
            let mut sc = Scene {
                name: name.clone(),
                what: String::new(),
                start: Start::Boot,
                frames: 0,
                shots: Vec::new(),
                presses: Vec::new(),
                sticks: Vec::new(),
                warps: Vec::new(),
                god: false,
                effects: vec!["all".to_string()],
                force_fx: String::new(),
                skip_events: true,
                pc_boot: false,
                full_disc: false,
                native: String::new(),
                display: None,
                smooth,
                limits: Limits::default(),
                source: false,
            };
            let mut every: Option<u64> = None;
            let mut from = 0u64;
            let mut pc_boot: Option<bool> = None;
            let mut native_over: Option<String> = None;
            let err = |k: &str, v: &str| format!("[{name}] {k} = {v}: bad value");
            for (k, v) in kv {
                match k.as_str() {
                    "what" => sc.what = v.clone(),
                    "snapshot" => sc.start = Start::Snapshot(dir.join(v)),
                    "start" => sc.start = Start::Debug(v.clone()),
                    "frames" => sc.frames = v.parse().map_err(|_| err(k, v))?,
                    "shots" => {
                        sc.shots = parse_list(v).iter().map(|x| x.parse().map_err(|_| err(k, v))).collect::<Result<_, _>>()?
                    }
                    "every" => every = Some(v.parse().map_err(|_| err(k, v))?),
                    "from" => from = v.parse().map_err(|_| err(k, v))?,
                    "presses" => {
                        let (file, shift) = match v.rsplit_once('@') {
                            Some((f, n)) => (f.trim(), n.trim().parse().map_err(|_| err(k, v))?),
                            None => (v.as_str(), 0),
                        };
                        read_tokens(&dir.join(file), shift, &mut sc)?
                    }
                    "press" => {
                        for p in parse_list(v) {
                            sc.presses.push(parse_press(&p)?);
                        }
                    }
                    "stick" => {
                        for p in parse_list(v) {
                            sc.sticks.push(parse_stick(&p)?);
                        }
                    }
                    "warp" => {
                        for p in parse_list(v) {
                            let (f, place) = p.split_once(':').ok_or(err(k, v))?;
                            sc.warps.push((f.parse().map_err(|_| err(k, v))?, place.to_string()));
                        }
                    }
                    "god" => sc.god = bool_of(v),
                    "source" => sc.source = bool_of(v),
                    "skip_events" => sc.skip_events = bool_of(v),
                    "pc_boot" => pc_boot = Some(bool_of(v)),
                    "disc" => sc.full_disc = v.eq_ignore_ascii_case("full"),
                    "native" => native_over = Some(v.clone()),
                    "smooth" => sc.smooth = bool_of(v),
                    "force_fx" => sc.force_fx = v.trim().to_string(),
                    "effects" => sc.effects = v.split(',').map(|e| e.trim().to_string()).filter(|e| !e.is_empty()).collect(),
                    "display" => {
                        let (w, h) = v.split_once('x').ok_or(err(k, v))?;
                        sc.display = Some((w.parse().map_err(|_| err(k, v))?, h.parse().map_err(|_| err(k, v))?));
                    }
                    "threshold" => lim.threshold = Some(v.parse().map_err(|_| err(k, v))?),
                    "max_over_pct" => lim.max_over_pct = Some(v.parse().map_err(|_| err(k, v))?),
                    "min_psnr" => lim.min_psnr = Some(v.parse().map_err(|_| err(k, v))?),
                    "ignore" => {
                        for r in v.split(';').flat_map(|r| r.split_whitespace()) {
                            let n: Vec<u32> = r.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                            if n.len() != 4 {
                                return Err(err(k, v));
                            }
                            lim.ignore.push([n[0], n[1], n[2], n[3]]);
                        }
                    }
                    o => return Err(format!("[{name}] unknown key `{o}`")),
                }
            }
            if name == "suite" {
                if let Some(n) = native_over {
                    native = n;
                }
                smooth = sc.smooth;
                base = lim;
                continue;
            }
            if let Some(k) = every {
                let k = k.max(1);
                sc.shots = (from..sc.frames).filter(|f| (f - from) % k == k - 1).collect();
            }
            if sc.frames == 0 {
                sc.frames = sc.shots.iter().max().map_or(0, |m| m + 1);
            }
            if sc.shots.is_empty() || sc.frames == 0 {
                return Err(format!("[{name}] needs frames and shots (or every)"));
            }
            sc.shots.sort_unstable();
            sc.shots.dedup();
            sc.shots.retain(|&f| f < sc.frames);
            sc.pc_boot = pc_boot.unwrap_or(matches!(sc.start, Start::Snapshot(_)));
            sc.native = native_over.unwrap_or_else(|| native.clone());
            sc.limits = base.merged(&lim);
            scenes.push(sc);
        }
        // Every snapshot dropped into `snapshots/` that no section names
        // is a scene too (an F5 save copied in, named after the file).
        let named: Vec<PathBuf> = scenes
            .iter()
            .filter_map(|s: &Scene| match &s.start {
                Start::Snapshot(p) => Some(p.clone()),
                _ => None,
            })
            .collect();
        if let Ok(rd) = std::fs::read_dir(dir.join("snapshots")) {
            let mut extra: Vec<PathBuf> = rd
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|x| x == "sorsnap") && !p.to_string_lossy().contains(".prev."))
                .filter(|p| !named.iter().any(|n| n == p))
                .collect();
            extra.sort();
            for p in extra {
                let name = p.file_stem().map_or("snapshot".into(), |s| s.to_string_lossy().into_owned());
                if scenes.iter().any(|s: &Scene| s.name == name) {
                    continue;
                }
                scenes.push(Scene {
                    name,
                    what: format!("F5 save {}", p.file_name().map_or(String::new(), |f| f.to_string_lossy().into_owned())),
                    start: Start::Snapshot(p),
                    frames: 240,
                    shots: vec![10, 60, 120, 239],
                    presses: Vec::new(),
                    sticks: Vec::new(),
                    warps: Vec::new(),
                    god: false,
                    skip_events: true,
                    pc_boot: true,
                    full_disc: true,
                    native: native.clone(),
                    display: None,
                    smooth,
                    effects: vec!["all".to_string()],
                    force_fx: String::new(),
                    limits: base.clone(),
                    source: false,
                });
            }
        }
        Ok(Suite { dir, scenes })
    }
}
