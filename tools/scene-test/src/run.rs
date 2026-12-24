//! One run of one scene (a child process: `SOR_NATIVE` is read when the
//! machine is made, so the GS run and the native run are separate
//! processes). Writes `fNNNNN.png` per shot, `hashes.txt` (a RAM hash for
//! every frame), and `result.txt` (`ok`, or what went wrong).

use std::fmt::Write as _;
use std::io::Read as _;
use std::path::{Path, PathBuf};

use sor_machine::disc::FileDisc;
use sor_machine::{Boot, BootOptions, RunState};
use sor_platform::cdvd::Disc;
use sor_render::{Renderer, Settings};

use crate::suite::{Scene, Start};

pub struct DiscArgs {
    pub iso: Option<PathBuf>,
    /// An installed `game` folder (what reforged plays from).
    pub game: Option<PathBuf>,
    pub partial: Option<(PathBuf, PathBuf)>,
    pub elf: Option<PathBuf>,
}

/// A partial image (see `sor_machine::disc::PartialDisc`) that, instead of
/// stopping at the first missing sector, reads it as zeros and lists it in
/// `missing.txt`, so one run names every sector a scene still needs.
struct SparseDisc {
    file: FileDisc,
    present: Vec<(u32, u32)>,
    missing: std::sync::Arc<std::sync::Mutex<Vec<u32>>>,
}

impl Disc for SparseDisc {
    fn sectors(&self) -> u32 {
        self.file.sectors()
    }
    fn read_sector(&mut self, lsn: u32, out: &mut [u8; 2048]) -> bool {
        if self.present.iter().any(|&(s, n)| lsn >= s && lsn < s.saturating_add(n)) {
            return self.file.read_sector(lsn, out);
        }
        if let Ok(mut m) = self.missing.lock() {
            if m.last() != Some(&lsn) {
                m.push(lsn);
            }
        }
        out.fill(0);
        true
    }
}

type Missing = std::sync::Arc<std::sync::Mutex<Vec<u32>>>;

fn open_disc(disc: &DiscArgs) -> Result<(Box<dyn Disc + Send>, Missing), String> {
    let missing: Missing = Default::default();
    let d: Box<dyn Disc + Send> = match (&disc.game, &disc.iso, &disc.partial) {
        (Some(g), _, _) => Box::new(sor_install::ExtractedDisc::open(g)?),
        (None, Some(p), _) => Box::new(FileDisc::open(p).map_err(|e| format!("{}: {e}", p.display()))?),
        (None, None, Some((i, r))) => {
            let file = FileDisc::open(i).map_err(|e| format!("{}: {e}", i.display()))?;
            let text = std::fs::read_to_string(r).map_err(|e| format!("{}: {e}", r.display()))?;
            let present = text
                .lines()
                .filter_map(|l| {
                    let mut it = l.split_whitespace();
                    Some((it.next()?.parse().ok()?, it.next()?.parse().ok()?))
                })
                .collect();
            Box::new(SparseDisc { file, present, missing: missing.clone() })
        }
        _ => return Err("give --game FOLDER, --iso GAME.iso or --partial IMG RANGES".into()),
    };
    Ok((d, missing))
}

fn parse_place(v: &str) -> Result<sor_machine::debug::Place, String> {
    let mut it = v.split(':');
    let area = u16::from_str_radix(it.next().unwrap_or(""), 16).map_err(|_| format!("place `{v}`: hex area"))?;
    let door = it.next().map_or(Ok(0), |d| d.parse().map_err(|_| format!("place `{v}`: door")))?;
    let scene = it.next().map(|d| d.parse().map_err(|_| format!("place `{v}`: scene"))).transpose()?;
    Ok(sor_machine::debug::Place { area, door, scene, ..Default::default() })
}

/// A snapshot file's game part and front-end part: reforged's `.sorsnap`
/// (F5), or a bare machine snapshot (`sor-boot --snap-out`, maybe gzipped),
/// which has no graphics state.
fn read_snapshot(path: &Path) -> Result<(Vec<u8>, Option<Vec<u8>>), String> {
    let mut file = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    if file.starts_with(&[0x1f, 0x8b]) {
        let mut out = Vec::new();
        flate2::read::GzDecoder::new(&file[..]).read_to_end(&mut out).map_err(|e| format!("{}: {e}", path.display()))?;
        file = out;
    }
    if !file.starts_with(b"SORSNAP1") {
        return Ok((file, None));
    }
    // Layout as app/reforged/src/snapshots.rs writes it.
    const HEADER: usize = 8 + 4 + 4 + 8 + 8 + 4 + 8;
    if file.len() < HEADER {
        return Err("snapshot file is damaged".into());
    }
    let len = u64::from_le_bytes(file[36..44].try_into().unwrap_or([0; 8]));
    let mut body = Vec::new();
    flate2::read::DeflateDecoder::new(&file[HEADER..])
        .take(len)
        .read_to_end(&mut body)
        .map_err(|_| "snapshot file is damaged".to_string())?;
    let part = |at: usize| -> Result<(usize, usize), String> {
        let n = body.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize).ok_or("damaged")?;
        if at + 4 + n > body.len() {
            return Err("snapshot file is damaged".into());
        }
        Ok((at + 4, at + 4 + n))
    };
    let (a, b) = part(0)?;
    let (c, d) = part(b)?;
    Ok((body[a..b].to_vec(), Some(body[c..d].to_vec())))
}

fn ram_hash(ram: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for w in ram.chunks_exact(8) {
        h = (h ^ u64::from_le_bytes(w.try_into().unwrap_or([0; 8]))).wrapping_mul(0x0100_0000_01b3);
    }
    h
}

fn write_png(path: &Path, w: u32, h: u32, rgba: &[u8]) -> Result<(), String> {
    native_diff::Image { width: w, height: h, rgba: rgba.to_vec() }.save(path)
}

/// A `.sorsnap` as reforged writes it (so F6 and the save browser can
/// load scenes made here too).
fn encode_sorsnap(game: &[u8], frontend: &[u8], frame: u64) -> Vec<u8> {
    use std::io::Write as _;
    let mut body = Vec::with_capacity(game.len() + frontend.len() + 8);
    body.extend_from_slice(&(game.len() as u32).to_le_bytes());
    body.extend_from_slice(game);
    body.extend_from_slice(&(frontend.len() as u32).to_le_bytes());
    body.extend_from_slice(frontend);
    let mut crc = flate2::Crc::new();
    crc.update(&body);
    let when = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let mut out = Vec::new();
    out.extend_from_slice(b"SORSNAP1");
    out.extend_from_slice(&1u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&when.to_le_bytes());
    out.extend_from_slice(&frame.to_le_bytes());
    out.extend_from_slice(&crc.sum().to_le_bytes());
    out.extend_from_slice(&(body.len() as u64).to_le_bytes());
    let mut z = flate2::write::DeflateEncoder::new(out, flate2::Compression::default());
    let _ = z.write_all(&body);
    z.finish().unwrap_or_default()
}

/// `--capture`: run the scene up to frame `at` (or the first frame after
/// it where a snapshot can be taken) and write a `.sorsnap` there, so a
/// long boot becomes a scene that starts right at the moment.
pub struct Capture {
    pub at: u64,
    pub to: PathBuf,
}

/// Runs `scene` into `out`. Errors are also written to `result.txt`.
pub fn run(scene: &Scene, disc: &DiscArgs, out: &Path, capture: Option<&Capture>) -> Result<(), String> {
    std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    let (d, missing) = open_disc(disc)?;
    let mut r = run_inner(scene, d, disc, out, capture);
    let missing = missing.lock().map(|m| m.clone()).unwrap_or_default();
    if !missing.is_empty() {
        let mut t = String::new();
        for l in &missing {
            let _ = writeln!(t, "{l}");
        }
        let _ = std::fs::write(out.join("missing.txt"), t);
        if r.is_ok() {
            r = Err(format!("the disc image lacks {} sectors (first {}); read as zeros, so this run is not valid", missing.len(), missing[0]));
        }
    }
    let _ = std::fs::write(out.join("result.txt"), match &r {
        Ok(()) => "ok\n".to_string(),
        Err(e) => format!("error: {e}\n"),
    });
    r
}

fn run_inner(scene: &Scene, d: Box<dyn Disc + Send>, disc: &DiscArgs, out: &Path, capture: Option<&Capture>) -> Result<(), String> {
    let elf = disc.elf.as_ref().map(|p| std::fs::read(p).map_err(|e| format!("{}: {e}", p.display()))).transpose()?;
    // As reforged plays: past unported calls rather than stopping.
    let mut opts = BootOptions { lenient: true, ..Default::default() };
    if scene.pc_boot {
        opts.pc_boot = Some(Default::default());
    }
    // SOR_SCENE_MODS=DIR: run with that mods folder (file/model swaps,
    // patches), as the game does with mods\. Only files loaded after the
    // scene's start change: use a boot scene (no snapshot) for models.
    let mut mods = std::env::var_os("SOR_SCENE_MODS").map(|d| sor_mod::Mods::load(Path::new(&d)));
    let d = match &mut mods {
        Some(m) => m.prepare_disc_with_elf(d, elf.as_deref()),
        None => d,
    };
    let mut boot = Boot::new(d, elf, opts)?;
    if let (Some(md), Some(m)) = (&mut mods, boot.machine()) {
        md.install(m);
        eprint!("{}", md.report());
    }
    if let Some(m) = boot.machine() {
        if sor_machine::native::install_post_test_patch(m)? {
            eprintln!("scene-test: SOR_TEST_SCREFC edits effect parameters");
        }
    }
    let dbg = match &scene.start {
        Start::Debug(_) => true,
        _ => scene.god || !scene.warps.is_empty() || std::env::var_os("SOR_SCENE_ONE_HIT").is_some(),
    };
    let warps: Vec<(u64, sor_machine::debug::Place)> =
        scene.warps.iter().map(|(f, p)| parse_place(p).map(|p| (*f, p))).collect::<Result<_, _>>()?;
    if let Some(m) = boot.machine() {
        match sor_machine::fxforce::Force::parse(&scene.force_fx) {
            Some(f) => {
                sor_machine::fxforce::install(m, f, vec![0, 1, 2, 3]);
            }
            None if !scene.force_fx.is_empty() => return Err(format!("force_fx: nothing known in `{}`", scene.force_fx).into()),
            None => {
                sor_machine::fxforce::install_from_env(m);
            }
        }
    }
    // SOR_SCENE_DELTA=1,2.5,1: delta-time scales, one per frame, cycled.
    let delta_pat: Vec<f32> = std::env::var("SOR_SCENE_DELTA").ok()
        .map(|v| v.split(',').filter_map(|x| x.trim().parse().ok()).collect()).unwrap_or_default();
    let delta_scale = (!delta_pat.is_empty()).then(|| {
        let s = sor_machine::delta::Scale::default();
        if let Some(m) = boot.machine() { sor_machine::delta::install(m, s.clone()); }
        s
    });
    let dbg = if dbg {
        let m = boot.machine().ok_or("no machine")?;
        let h = sor_machine::debug::install(m);
        {
            let mut c = h.lock().map_err(|_| "debug lock")?;
            if let Start::Debug(p) = &scene.start {
                c.start = Some(parse_place(p)?);
            }
            c.god = scene.god;
            // SOR_SCENE_ONE_HIT=1: enemies die in one hit (to test deaths).
            c.one_hit = std::env::var_os("SOR_SCENE_ONE_HIT").is_some();
        }
        Some(h)
    } else {
        None
    };
    // SOR_SCENE_STATS=1: the achievements' read-only stats hooks, counts
    // printed at the end (the RAM hashes must not change).
    let stat_hook = std::env::var_os("SOR_SCENE_STATS").is_some().then(|| {
        let h = sor_machine::stats::Handle::default();
        if let Some(m) = boot.machine() {
            sor_machine::stats::install(m, h.clone());
        }
        h
    });
    // SOR_SCENE_SUBS=percent,background: subtitle size and background
    // (sor_machine::subtitles), e.g. 150,2.
    if let Ok(v) = std::env::var("SOR_SCENE_SUBS") {
        let n: Vec<u32> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
        let h = sor_machine::subtitles::Handle::default();
        h.set(n.first().copied().unwrap_or(150), n.get(1).copied().unwrap_or(2) as u8);
        if let Some(m) = boot.machine() {
            sor_machine::subtitles::install(m, h);
        }
    }
    let mut fe_state = None;
    if let Start::Snapshot(p) = &scene.start {
        let (game, fe) = read_snapshot(p)?;
        boot.restore(&game).map_err(|e| format!("{}: {e}", p.display()))?;
        fe_state = fe;
    }
    let table = sor_vu1::ProgramTable::from_ram(&boot.machine().ok_or("no machine")?.ram.main);
    let mut fe = sor_gfx::Frontend::new(table);
    if let Some(s) = &fe_state {
        fe.load_state(s).map_err(|e| format!("graphics state: {e}"))?;
    }
    // SOR_SCENE_DISPLAY=3840x2160: draw at that screen's scale (profiling).
    let mut settings = match std::env::var("SOR_SCENE_DISPLAY").ok().and_then(|v| {
        let (w, h) = v.split_once('x')?;
        Some((w.trim().parse::<u32>().ok()?, h.trim().parse::<u32>().ok()?))
    }) {
        Some((w, h)) => Settings::for_display(w, h),
        None => Settings::default(),
    };
    settings.smooth_textures = scene.smooth;
    // SOR_SCENE_WIDE=16:9 (or any W:H): wide screen, as the game sets it.
    let wide = std::env::var("SOR_SCENE_WIDE").ok().and_then(|v| {
        let (a, b) = v.split_once(':')?;
        Some(a.trim().parse::<f32>().ok()? / b.trim().parse::<f32>().ok()?)
    });
    // SOR_SCENE_HUD_SCALE=1.4: the extras' HUD size (wide screen only).
    if let Some(k) = std::env::var("SOR_SCENE_HUD_SCALE").ok().and_then(|v| v.trim().parse::<f32>().ok()) {
        sor_render::access::set_hud_scale(k);
    }
    if let Some(a) = wide {
        settings.widescreen = true;
        settings.aspect = a;
        fe.vif1.widescreen = true;
        fe.vif1.squeeze = sor_vu1::squeeze_for(a);
    }
    // SOR_SCENE_FOV=1.3: the F1 field of view.
    if let Some(f) = std::env::var("SOR_SCENE_FOV").ok().and_then(|v| v.trim().parse::<f32>().ok()) {
        settings.fov = f;
        fe.vif1.fov = f;
    }
    // SOR_SCENE_TIMING=1: per-frame render timing (60-frame averages) on
    // stderr; =sync also waits for the GPU after each frame.
    let timing = std::env::var("SOR_SCENE_TIMING").ok();
    let sync = timing.as_deref() == Some("sync");
    let mut tsum = [0f64; 4];
    let mut tn = 0u32;
    // SOR_SCENE_REPLAY=0.5,1: after each shot frame, draw it again between
    // ticks at those alphas (sor_render `replay`) and save the pictures as
    // fNNNNN-rA.png; SOR_SCENE_REPLAY_EVERY=1 replays every frame at the
    // first alpha too (cost), timing printed with SOR_SCENE_TIMING.
    let replay_alphas: Vec<f32> = std::env::var("SOR_SCENE_REPLAY")
        .ok()
        .map(|v| v.split(',').filter_map(|a| a.trim().parse().ok()).collect())
        .unwrap_or_default();
    let replay_every = std::env::var_os("SOR_SCENE_REPLAY_EVERY").is_some();
    // SOR_SCENE_REPLAY_EVERY=all: every frame at every alpha (as the game
    // does with in-between frames on: the real frame, then replays).
    let replay_every_all = std::env::var("SOR_SCENE_REPLAY_EVERY").is_ok_and(|v| v == "all");
    // SOR_SCENE_SEQ=FROM-TO: every picture shown in those frames, in the
    // order shown (real frame, then its replays), as seq/NNNNN-fF[-rA].png
    // (checking anti-aliasing over moving pictures).
    let seq: Option<(u64, u64)> = std::env::var("SOR_SCENE_SEQ").ok().and_then(|v| {
        let (a, b) = v.split_once('-')?;
        Some((a.trim().parse().ok()?, b.trim().parse().ok()?))
    });
    let mut seq_n = 0u32;
    if seq.is_some() {
        std::fs::create_dir_all(out.join("seq")).map_err(|e| e.to_string())?;
    }
    // SOR_SCENE_REPLAY_HOLD=1: as the game does with in-between frames on:
    // a frame is not presented, only replayed at every alpha (the list
    // should end with 1), and the alpha-1 replay is the shot.
    let live_fx = std::env::var_os("SOR_SCENE_LIVE_FX").is_some();
    let mut fx_was = std::collections::VecDeque::new();
    let replay_hold = std::env::var_os("SOR_SCENE_REPLAY_HOLD").is_some() && !replay_alphas.is_empty();
    let mut rsum = 0f64;
    let mut rn = 0u32;
    // SOR_SCENE_CROSSHAIR=style,colour,size: the crosshair on every picture.
    if let Ok(v) = std::env::var("SOR_SCENE_CROSSHAIR") {
        let n: Vec<u8> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
        sor_render::access::set_crosshair(n.first().copied().unwrap_or(2), n.get(1).copied().unwrap_or(0), n.get(2).copied().unwrap_or(1));
    }
    if let Some(n) = std::env::var("SOR_SCENE_FILTER")
        .ok()
        .and_then(|v| v.trim().parse::<u8>().ok())
    {
        sor_render::access::set_colour_filter(n, 1.0);
    }
    for n in &scene.effects {
        // `all` (the default): every game effect drawn, so the native run
        // never drops one the GS run has to keep; `off`: none.
        if n == "all" || n == "original" {
            settings.effects = sor_render::effects::Effects::ALL_ON;
            continue;
        }
        if n == "off" || n == "none" {
            continue;
        }
        // `modern`: the PC post chain (edge smoothing, bloom, grain,
        // grading) in place of the game's own versions of those.
        if n == "modern" {
            use sor_render::effects::Effect as E;
            for e in [E::EdgeSmoothing, E::Bloom, E::FilmGrain, E::ColourGrading] {
                settings.modern_effects.set(e, true);
            }
            continue;
        }
        // `modern:film_grain`: one of the PC ones alone.
        if let Some(e) = n.strip_prefix("modern:").and_then(sor_render::effects::Effect::from_name) {
            settings.modern_effects.set(e, true);
            continue;
        }
        match sor_render::effects::Effect::from_name(n) {
            Some(e) => settings.effects.set(e, true),
            None => return Err(format!("effects: unknown effect `{n}`")),
        }
    }
    // Modern ones replace the game's.
    let modern = settings.modern_effects;
    for e in sor_render::effects::Effect::ALL {
        if modern.on(e) {
            settings.effects.set(e, false);
        }
    }
    // SOR_SCENE_GAME_HUD=1: the HUD, the PC frame and the effects as the game sets them.
    let game_hud = std::env::var_os("SOR_SCENE_GAME_HUD").is_some();
    // (SOR_SCENE_KEEP_FX=1: but the game's own where `effects` has them on.)
    if game_hud && std::env::var_os("SOR_SCENE_KEEP_FX").is_none() {
        for e in sor_render::effects::Effect::ALL {
            if settings.effects.on(e) {
                settings.modern_effects.set(e, true);
                settings.effects.set(e, false);
            }
        }
    }
    let mut r = Renderer::new(settings).map_err(|e| e.to_string())?;
    if game_hud {
        sor_machine::native::hud::pc::set(true);
        sor_machine::native::hud::pc::set_modern(true);
        r.set_hud_art(true);
        r.set_hud_native(true);
        r.set_pc_frame(true);
        // SOR_SCENE_HUD_NAMES=1: its parts named by the routine that draws
        // them, as in the game (labels over things, the edges).
        if let (Some(m), true) = (boot.machine(), std::env::var_os("SOR_SCENE_HUD_NAMES").is_some()) {
            sor_machine::native::hud::pc::install(m);
        }
    }
    // The game's footsteps (read-only hook), as the game hands them over.
    let steps = sor_render::GroundSteps::default();
    if let Some(m) = boot.machine() {
        let q = steps.clone();
        sor_machine::footsteps::install(
            m,
            Box::new(move |s| {
                let mut v = q.lock().unwrap_or_else(|e| e.into_inner());
                if v.len() < 128 {
                    v.push(sor_render::GroundStep { pos: s.pos, ground: s.ground, kind: s.kind });
                }
            }),
        );
    }
    r.set_ground_steps(steps);
    // Path tracing as the game's F1 setting gives it: SOR_RT_PT=1 turns it
    // on, and DLSS Ray Reconstruction denoises it unless SOR_RT_RR=0 (needs
    // a `--features dlss` build; otherwise the path tracer's own denoiser).
    if matches!(std::env::var("SOR_RT_PT").as_deref(), Ok("1") | Ok("on")) {
        r.set_path_tracing(true, true);
    }
    // The mods' texture packs (and their material maps), as the game uses them.
    if let Some(md) = &mods {
        r.set_texture_replacer(md.texture_replacer());
    }
    // SOR_SCENE_WIDE_ART=dir: 16:9 versions of full-screen 4:3 pictures,
    // as the game's wide-art packs give them (needs SOR_SCENE_WIDE).
    if let Ok(d) = std::env::var("SOR_SCENE_WIDE_ART") {
        r.set_wide_art(Some(Box::new(sor_mod::wideart::WideArtDir::new(std::path::Path::new(&d), false))));
    }
    // Detailed models (the mods' hd-meshes) as F1 > Display > Detailed
    // models gives them: off unless SOR_HD_MODELS=1 (read by set_hd_models).
    r.set_hd_models(false);
    // Fine strands off, as the game starts (`SOR_STRAND_HAIR=1` wins).
    r.set_strand_hair(false);
    // SOR_LOOKS=id,id..: character looks turned on by mod id (imported
    // models, octavianus-female), as F1 > Display > Agrippa/Octavianus.
    if let Ok(v) = std::env::var("SOR_LOOKS") {
        let bits = v.split(',').filter_map(|id| sor_mod::texpack::look_of_mod(id.trim())).fold(0, |a, b| a | b);
        sor_mod::texpack::LOOKS.store(bits, std::sync::atomic::Ordering::Relaxed);
        r.set_looks(bits);
    }
    if scene.display.is_some() {
        r.set_output(scene.display);
    }
    let mut hashes = String::new();
    let mut log = String::new();
    let mut stats = String::new();
    let frames = capture.map_or(scene.frames, |c| c.at + 600);
    if let Some(m) = boot.machine() {
        let i = sor_machine::debug::info(m);
        let _ = writeln!(log, "start: area {:03x} chapter {} game time {}", i.area, i.chapter, i.game_time);
    }
    // SOR_SCENE_LIVE_MODS=DIR@F[@id,id..]: at frame F load the mods in DIR
    // and hand them over mid-run, with those looks on, as an F1 character
    // import does in the game (texture replacer swap + meshes sent again).
    let live_mods: Option<(String, u64, String)> = std::env::var("SOR_SCENE_LIVE_MODS").ok().and_then(|v| {
        let mut it = v.split('@');
        let d = it.next()?.to_string();
        let f = it.next()?.trim().parse().ok()?;
        Some((d, f, it.next().unwrap_or("").to_string()))
    });
    let mut live_ease = sor_machine::live_pose::Ease::default();
    // SOR_SCENE_LIVE: the camera after the last frame, and that frame.
    let mut huds: std::collections::VecDeque<(u64, sor_render::HudLists)> = Default::default();
    let (mut live_cam, mut live_cam_at): (_, u64) = (Default::default(), u64::MAX - 1);
    let scene_input = |f: u64| {
        let buttons = scene.presses.iter().filter(|p| p.0 <= f && f < p.0 + 6).fold(0u16, |a, p| a | p.1);
        let mut input = sor_platform::pad::PadInput { buttons, ..Default::default() };
        for &(from, len, lx, ly) in &scene.sticks {
            if from <= f && f < from + len {
                input.sticks[2] = lx;
                input.sticks[3] = ly;
            }
        }
        // SOR_SCENE_RSTICK=FROM:LEN:RX:RY (decimal): the right stick
        // (camera) held over those frames.
        if let Ok(v) = std::env::var("SOR_SCENE_RSTICK") {
            let n: Vec<u64> = v.split(':').filter_map(|x| x.trim().parse().ok()).collect();
            if n.len() == 4 && n[0] <= f && f < n[0] + n[1] {
                input.sticks[0] = n[2] as u8;
                input.sticks[1] = n[3] as u8;
            }
        }
        input
    };
    for f in 0..frames {
        if let Some((d, at, ids)) = live_mods.as_ref().filter(|l| l.1 == f) {
            let md = sor_mod::Mods::load(Path::new(d));
            r.set_texture_replacer(md.texture_replacer());
            let bits = ids.split(',').filter_map(|id| sor_mod::texpack::look_of_mod(id.trim())).fold(0, |a, b| a | b);
            sor_mod::texpack::LOOKS.store(bits, std::sync::atomic::Ordering::Relaxed);
            r.set_looks(bits);
            sor_machine::native::resend_meshes();
            let _ = writeln!(log, "f{at}: mods from {d} handed over, looks {bits:#x}");
        }
        if let Some(m) = boot.machine() {
            let input = scene_input(f);
            let buttons = input.buttons;
            // SOR_SCENE_ORBIT=FROM:LEN:DEG (decimal): the PC orbit camera
            // on, turned DEG degrees a tick (mouse look) over those frames.
            if let Ok(v) = std::env::var("SOR_SCENE_ORBIT") {
                let n: Vec<f32> = v.split(':').filter_map(|x| x.trim().parse().ok()).collect();
                if n.len() == 3 {
                    let on = (n[0] as u64) <= f && f < (n[0] + n[1]) as u64;
                    m.orbit = Some(sor_machine::OrbitIn { yaw: if on { n[2].to_radians() } else { 0.0 }, ..Default::default() });
                }
            }
            // SOR_SCENE_LOOK=F:DEG,F:DEG..: the orbit camera's view turned on
            // the spot by that much at those frames (straight in between).
            // The place the picture is seen from stays the same, so all the
            // scene's light must too.
            if let Ok(v) = std::env::var("SOR_SCENE_LOOK") {
                let n: Vec<(f32, f32)> = v.split(',').filter_map(|p| p.split_once(':')).filter_map(|(a, b)| Some((a.trim().parse().ok()?, b.trim().parse().ok()?))).collect();
                let at = f as f32;
                let mut deg = n.first().map_or(0.0, |p| p.1);
                for w in n.windows(2) {
                    if at >= w[0].0 {
                        deg = w[0].1 + (w[1].1 - w[0].1) * ((at - w[0].0) / (w[1].0 - w[0].0).max(1e-3)).min(1.0);
                    }
                }
                m.look_aside = Some(deg.to_radians());
                m.orbit.get_or_insert_with(Default::default);
            }
            m.skip_event = scene.skip_events && buttons & 0x800 != 0;
            m.plat.pads.set_input(0, input);
            for &(_, p) in warps.iter().filter(|w| w.0 == f) {
                let ok = sor_machine::debug::warp(m, p);
                let _ = writeln!(log, "f{f}: warp to {:03x} {}", p.area, if ok { "requested" } else { "refused" });
            }
        }
        if let Some(ds) = &delta_scale { ds.set(delta_pat[f as usize % delta_pat.len()]); }
        let suppressed_before = fe.gs.suppressed;
        let ts = std::time::Instant::now();
        let o = boot.frame();
        let sim_ms = ts.elapsed().as_secs_f64() * 1000.0;
        if let Some(h) = &dbg {
            if let Ok(mut c) = h.lock() {
                for n in c.notes.drain(..) {
                    log.push_str(&n);
                }
            }
        }
        fe.apply_writes(&o.writes);
        if let Some((nf, claims)) = o.native.clone() {
            fe.native.retire_before(nf.frame.saturating_sub(8));
            for (owner, ranges) in claims {
                fe.native.claim(owner, ranges);
            }
            r.add_native(nf);
        }
        fe.submit(&o.packets);
        let field = boot.machine().map_or(0, |m| m.plat.hw.field() as u8);
        fe.vsync(field);
        let cmds = fe.take_commands();
        if let Some(path) = std::env::var_os("SOR_CMD_LOG") {
            cmd_log(std::path::Path::new(&path), f, &cmds, &fe.gs.mem);
        }
        let native_marks = cmds.iter().filter(|c| matches!(c, sor_gs::Command::Native { .. })).count();
        let gs_draws = cmds.iter().filter(|c| matches!(c, sor_gs::Command::Draw(_))).count();
        let t0 = std::time::Instant::now();
        // SOR_SCENE_LIGHT=N: every Nth frame that is no shot is dropped as
        // "Keep game speed" drops one (`execute_light`); the shots after it
        // must match a run without.
        let light_every = std::env::var("SOR_SCENE_LIGHT").ok().and_then(|v| v.trim().parse::<u64>().ok()).unwrap_or(0);
        if light_every > 0 && f % light_every == light_every - 1 && scene.shots.binary_search(&f).is_err() && r.execute_light(&cmds, &fe.gs.mem) {
            let _ = writeln!(log, "f{f}: dropped (light)");
            continue;
        }
        if !replay_alphas.is_empty() {
            // As the game does before a frame it will replay.
            r.before_frame(&cmds);
        }
        // SOR_SCENE_UNSEEN=1: the game's own frames are only kept for the
        // pictures between, as the game step on delta time does (use with
        // SOR_SCENE_REPLAY_HOLD=1).
        r.set_unseen(!replay_alphas.is_empty() && std::env::var_os("SOR_SCENE_UNSEEN").is_some());
        r.execute(&cmds, &fe.gs.mem);
        // SOR_SCENE_TARGETS=1: every render target at each shot (debug).
        if std::env::var_os("SOR_SCENE_TARGETS").is_some() && scene.shots.binary_search(&f).is_ok() {
            for ((fbp, fbw), w, h, px) in r.read_targets() {
                write_png(&out.join(format!("t{f:05}-{fbp:x}-{fbw}.png")), w, h, &px)?;
            }
        }
        let t1 = std::time::Instant::now();
        // SOR_SCENE_AA_SWITCH=F:mode: anti-aliasing changes at frame F (as
        // in F1 mid-game).
        if let Some((af, m)) = std::env::var("SOR_SCENE_AA_SWITCH").ok().and_then(|v| { let (a, b) = v.split_once(':')?; Some((a.trim().parse::<u64>().ok()?, sor_render::AntiAliasing::parse(b)?)) }) {
            if f == af { r.set_anti_aliasing(m); }
        }
        // SOR_SCENE_APP_ORDER=1: as the game does with in-between frames
        // (keep the frame, then present the kept one).
        let app_order = !replay_alphas.is_empty() && std::env::var_os("SOR_SCENE_APP_ORDER").is_some();
        if app_order {
            r.keep_frame(cmds.clone(), fe.gs.mem.clone(), fe.gs.priv_regs);
        }
        let tex = if replay_hold { None } else if app_order { r.present_kept() } else { r.present(&fe.gs.priv_regs, &fe.gs.mem) };
        // SOR_SCENE_RESCALE=F:WxH: at frame F the output changes (a settings
        // change) and the picture is shown again without a new frame (the
        // game is stopped under the settings menu): saved as fF-rescaled.png.
        if let Some((rf, w, h)) = std::env::var("SOR_SCENE_RESCALE").ok().and_then(|v| {
            let (a, b) = v.split_once(':')?;
            let (w, h) = b.split_once('x')?;
            Some((a.trim().parse::<u64>().ok()?, w.trim().parse::<u32>().ok()?, h.trim().parse::<u32>().ok()?))
        }) {
            if f == rf {
                r.set_output(Some((w, h)));
                if let Some(t) = r.present(&fe.gs.priv_regs, &fe.gs.mem) {
                    let (w, h, px) = r.read_rgba(&t);
                    write_png(&out.join(format!("f{f:05}-rescaled.png")), w, h, &px)?;
                }
            }
        }
        let t2 = std::time::Instant::now();
        let in_seq = seq.is_some_and(|(a, b)| f >= a && f <= b);
        if in_seq {
            if let Some(t) = &tex {
                let (w, h, px) = r.read_rgba(t);
                write_png(&out.join(format!("seq/{seq_n:05}-f{f:05}.png")), w, h, &px)?;
                seq_n += 1;
            }
        }
        if !replay_alphas.is_empty() {
            let shot = scene.shots.binary_search(&f).is_ok();
            // The shot itself first: a replay draws over the frame buffer.
            if shot && !replay_hold {
                if let Some(t) = &tex {
                    let (w, h, px) = r.read_rgba(t);
                    write_png(&out.join(format!("f{f:05}.png")), w, h, &px)?;
                }
            }
            if !app_order {
                r.keep_frame(cmds.clone(), fe.gs.mem.clone(), fe.gs.priv_regs);
            }
            let alphas: &[f32] = if shot || replay_hold || replay_every_all {
                &replay_alphas
            } else if replay_every {
                &replay_alphas[..1]
            } else {
                &[]
            };
            // SOR_SCENE_LIVE=1: those pictures show the newest tick moved
            // towards where the game's own code says it is heading (the
            // game step on delta time, `sor_machine::live`), with the next
            // frame's input. The picture at 1 is the next frame's at 0.
            let live = std::env::var_os("SOR_SCENE_LIVE").is_some();
            if live {
                boot.live_watch(true);
                boot.live_fx_watch(live_fx);
            } else if live_fx {
                // SOR_SCENE_LIVE_FX=1 without the game step: the effects
                // between the two steps the pictures lie between. The items
                // drawn now are those of the step before the last.
                boot.live_fx_watch(true);
                fx_was.push_front(boot.drawn().fx);
                fx_was.truncate(3);
                let of = |i: usize| fx_was.get(i).cloned().flatten();
                r.set_live_fx(of(1).zip(of(2)), None);
            }
            if live {
                huds.extend(boot.drawn().fx.map(|x| (f, x.hud.clone())));
                while huds.len() > 4 {
                    huds.pop_front();
                }
            }
            let mut heading: Option<sor_machine::live::Poses> = None;
            for &a in alphas {
                if live && live_cam_at + 1 == f {
                    r.set_drawn_camera(Some(live_cam));
                    let from = boot.drawn();
                    let scope = if heading.is_none() { sor_machine::live::Scope::Wide } else { sor_machine::live::Scope::Near };
                    let t = std::time::Instant::now();
                    let to = boot.live(scope, scene_input(f + 1));
                    let _ = writeln!(log, "f{f} a{a}: live {:?} {:.2} ms", to.as_ref().map(|t| t.0.models.len()), t.elapsed().as_secs_f64() * 1000.0);
                    if let Some((to, _)) = to {
                        heading = Some(match heading.take() {
                            Some(wide) => wide.with_near(&to),
                            None => to,
                        });
                    }
                    let table = |p: &sor_machine::live::Poses| p.models.iter().map(|(&k, j)| (k, std::sync::Arc::from(&j[..]))).collect();
                    r.set_heading(heading.as_ref().map(|to| sor_render::Heading { was: None, moment: None,
                        from: table(&from),
                        now: table(&live_ease.picture(f, &from, to, a)),
                        cam_from: (from.ws, from.wc),
                        cam_now: sor_machine::live::camera_at(&from, to, a),
                    }));
                    let fx = |p: Option<&sor_machine::live::Poses>| p.and_then(|p| p.fx.clone());
                    r.set_live_fx(fx(Some(&from)).zip(fx(heading.as_ref())), Some(a));
                    r.set_live_hud(heading.as_ref().map(|to| sor_render::LiveHud { steps: huds.iter().cloned().collect(), moment: f as f64 + a as f64, ws: sor_machine::live::camera_at(&from, to, a).0 }));
                }
                let rt = std::time::Instant::now();
                let pic = r.replay(a);
                if sync {
                    let _ = r.device.poll(gpu::PollType::wait_indefinitely());
                }
                rsum += rt.elapsed().as_secs_f64() * 1000.0;
                rn += 1;
                if in_seq {
                    if let Some(t) = &pic {
                        let (w, h, px) = r.read_rgba(t);
                        write_png(&out.join(format!("seq/{seq_n:05}-f{f:05}-r{a}.png")), w, h, &px)?;
                        seq_n += 1;
                    }
                }
                if shot {
                    match pic {
                        Some(t) => {
                            let (w, h, px) = r.read_rgba(&t);
                            let name = if replay_hold && a >= 1.0 { format!("f{f:05}.png") } else { format!("f{f:05}-r{a}.png") };
                            write_png(&out.join(name), w, h, &px)?;
                        }
                        None => eprintln!("replay f{f} alpha {a}: no picture (can replay: {})", r.can_replay()),
                    }
                }
            }
            // SOR_SCENE_LIVE_VIEWS=1: the same moments as a split screen of
            // two (the second player 300 units aside) and as a headset's
            // left eye: fNNNNN-rA-split.png and fNNNNN-rA-eye.png.
            if live && shot && heading.is_some() && std::env::var_os("SOR_SCENE_LIVE_VIEWS").is_some() {
                let from = boot.drawn();
                for &a in alphas {
                    r.set_heading(heading.as_ref().map(|to| sor_render::Heading { was: None, moment: None,
                        from: from.models.iter().map(|(&k, j)| (k, std::sync::Arc::from(&j[..]))).collect(),
                        now: live_ease.picture(f, &from, to, a).models.iter().map(|(&k, j)| (k, std::sync::Arc::from(&j[..]))).collect(),
                        cam_from: (from.ws, from.wc),
                        cam_now: sor_machine::live::camera_at(&from, to, a),
                    }));
                    let fx = |p: Option<&sor_machine::live::Poses>| p.and_then(|p| p.fx.clone());
                    r.set_live_fx(fx(Some(&from)).zip(fx(heading.as_ref())), Some(a));
                    r.set_live_hud(heading.as_ref().map(|to| sor_render::LiveHud { steps: huds.iter().cloned().collect(), moment: f as f64 + a as f64, ws: sor_machine::live::camera_at(&from, to, a).0 }));
                    let pl = boot.player_model();
                    let at = |p: &sor_machine::live::Poses| pl.and_then(|k| p.models.get(&k)).and_then(|j| j.first()).map_or([0.0; 3], |m| [m[3][0], m[3][1], m[3][2]]);
                    let (p0, p1) = (at(&from), heading.as_ref().map_or([0.0; 3], &at));
                    let aside = |p: [f32; 3]| [p[0] + 300.0, p[1], p[2]];
                    let was = r.replace_split(sor_render::split_views(&[(0, p1, p0), (1, aside(p1), aside(p0))]));
                    let split = r.replay(a);
                    r.set_split(was);
                    // (SOR_SCENE_EYE_ROLL=degrees: the head on one side.)
                    let roll = std::env::var("SOR_SCENE_EYE_ROLL").ok().and_then(|v| v.trim().parse::<f32>().ok()).unwrap_or(0.0).to_radians() * 0.5;
                    let eye = |x: f32| sor_render::VrEye { fov: [-0.8, 0.7, 0.8, -0.8], position: [x, 0.0, 0.0], orientation: [0.0, 0.0, roll.sin(), roll.cos()] };
                    let view = sor_render::VrView { eyes: [eye(-0.032), eye(0.032)], units_per_metre: 100.0, follow_pitch: false, fovea: None };
                    let [left, right] = r.vr_eyes_for_test(&view, a).map_or([None, None], |e| e.map(Some));
                    for (t, tag) in [(split, "split"), (left, "eye"), (right, "eye2")] {
                        match t {
                            Some(t) => {
                                let (w, h, px) = r.read_rgba(&t);
                                write_png(&out.join(format!("f{f:05}-r{a}-{tag}.png")), w, h, &px)?;
                            }
                            None => eprintln!("live views f{f} a{a}: no {tag} picture"),
                        }
                    }
                }
            }
            if live {
                let now = boot.drawn();
                (live_cam, live_cam_at) = ((now.ws, now.wc), f);
            }
            // SOR_PHOTO_CAM=yaw,pitch,fwd,right,up: photo mode's free camera
            // on each shot frame, as fNNNNN-photo.png (and SOR_SCENE_FILTER=N
            // the colour filter on every picture).
            if shot {
                if let Some([yaw, pitch, fw, rg, up]) = sor_render::access::photo_env() {
                    sor_render::access::clear_camera();
                    sor_render::access::set_photo_camera(Some([
                        [1.0, 0.0, 0.0, 0.0],
                        [0.0, 1.0, 0.0, 0.0],
                        [0.0, 0.0, 1.0, 0.0],
                        [0.0, 0.0, 0.0, 1.0],
                    ]));
                    sor_render::access::set_hide_hud(true);
                    let _ = r.replay(1.0);
                    let base = sor_render::access::frozen_camera()
                        .and_then(|w| sor_render::access::FreeCamera::from_screen(&w));
                    eprintln!("photo f{f}: game camera {base:?}");
                    if let Some(b) = base {
                        let (yaw, pitch) = (yaw.to_radians(), pitch.to_radians());
                        let (fv, rv) = b.axes(yaw, pitch);
                        let pos: [f32; 3] =
                            std::array::from_fn(|i| fv[i] * fw + rv[i] * rg + b.up[i] * up);
                        sor_render::access::set_photo_camera(Some(b.inverse_move(pos, yaw, pitch)));
                        match r.replay(1.0) {
                            Some(t) => {
                                let (w, h, px) = r.read_rgba(&t);
                                write_png(&out.join(format!("f{f:05}-photo.png")), w, h, &px)?;
                            }
                            None => {
                                eprintln!("photo f{f}: no picture (can replay: {})", r.can_replay())
                            }
                        }
                    }
                    sor_render::access::set_photo_camera(None);
                    sor_render::access::set_hide_hud(false);
                }
            }
            // SOR_VR_EYES=yaw,pitch,ipd_m,units_per_metre[,fov_deg|game[,follow]]:
            // a VR frame's two eyes on each shot frame (fNNNNN-vr-L/R.png)
            // and the same frame flat without HUD (fNNNNN-vr-flat.png).
            // fov "game": the game's own field of view (with yaw, pitch and
            // ipd 0 the eyes must equal the flat picture).
            // SOR_SPLIT=x,y,z;x,y,z[;..]: split screen, one view per
            // player moved by that much from the game camera (game units),
            // on each shot frame: fNNNNN-split.png (tick) and
            // fNNNNN-split-half.png (alpha 0.5).
            if shot {
                if let Ok(v) = std::env::var("SOR_SPLIT") {
                    let shifts: Vec<[f32; 3]> = v
                        .split(';')
                        .map(|p| {
                            let n: Vec<f32> = p.split(',').filter_map(|x| x.trim().parse().ok()).collect();
                            [n.first().copied().unwrap_or(0.0), n.get(1).copied().unwrap_or(0.0), n.get(2).copied().unwrap_or(0.0)]
                        })
                        .collect();
                    // Player 1's position from guest RAM (the shifts are from it).
                    let p1 = boot.machine().map_or([0.0; 3], |m| {
                        let rd = |a: usize| u32::from_le_bytes([m.ram.main[a], m.ram.main[a + 1], m.ram.main[a + 2], m.ram.main[a + 3]]);
                        let w = rd(0x4e6e60) as usize & 0x1ff_ffff;
                        std::array::from_fn(|i| if w == 0 { 0.0 } else { f32::from_bits(rd(w + 0x90 + 4 * i)) })
                    });
                    let ps: Vec<(u8, [f32; 3], [f32; 3])> =
                        shifts.iter().enumerate().map(|(i, s)| (i as u8, std::array::from_fn(|k| p1[k] + s[k]), std::array::from_fn(|k| p1[k] + s[k]))).collect();
                    r.set_split(sor_render::split_views(&ps));
                    for (alpha, tag) in [(1.0, "split"), (0.5, "split-half")] {
                        match r.replay(alpha) {
                            Some(t) => {
                                let (w, h, px) = r.read_rgba(&t);
                                write_png(&out.join(format!("f{f:05}-{tag}.png")), w, h, &px)?;
                            }
                            None => eprintln!("split f{f}: no picture (can replay: {})", r.can_replay()),
                        }
                    }
                    eprintln!("split f{f}: {} split pictures", r.split_frames());
                    r.set_split(Vec::new());
                }
                if let Ok(v) = std::env::var("SOR_VR_EYES") {
                    vr_shot(&mut r, &v, f, out)?;
                }
            }
            if timing.is_some() && rn >= 60 {
                eprintln!("SCENE-REPLAY frame {f}: {:.2} ms per replay over {rn}", rsum / f64::from(rn));
                rsum = 0.0;
                rn = 0;
            }
        }
        if sync {
            let _ = r.device.poll(gpu::PollType::wait_indefinitely());
        }
        if timing.is_some() {
            let t3 = std::time::Instant::now();
            let ms = |a: std::time::Instant, b: std::time::Instant| (b - a).as_secs_f64() * 1000.0;
            tsum[0] += ms(t0, t1);
            tsum[1] += ms(t1, t2);
            tsum[2] += ms(t2, t3);
            tsum[3] += ms(t0, t3);
            tn += 1;
            // SOR_SCENE_SLOW_MS=N: every frame whose game step or render
            // took over N ms (one-off hunts).
            if let Some(n) = std::env::var("SOR_SCENE_SLOW_MS").ok().and_then(|v| v.trim().parse::<f64>().ok()) {
                if ms(t0, t3) > n || sim_ms > n {
                    eprintln!("SCENE-SLOW frame {f}: sim {sim_ms:.2} execute {:.2} present {:.2} gpu-wait {:.2} render total {:.2} ms", ms(t0, t1), ms(t1, t2), ms(t2, t3), ms(t0, t3));
                }
            }
            if tn == 60 {
                let n = f64::from(tn);
                eprintln!(
                    "SCENE-TIMING frame {f}: execute {:.2} present {:.2} gpu-wait {:.2} render total {:.2} ms/frame (sync {sync}, gs draws {gs_draws}, native marks {native_marks})",
                    tsum[0] / n, tsum[1] / n, tsum[2] / n, tsum[3] / n
                );
                tsum = [0.0; 4];
                tn = 0;
            }
        }
        if let Some(m) = boot.machine() {
            let _ = writeln!(hashes, "{f} {:016x}", ram_hash(&m.ram.main));
        }
        if scene.shots.binary_search(&f).is_ok() && capture.is_none() && replay_alphas.is_empty() {
            let _ = writeln!(stats, "{f} native_marks {native_marks} gs_draws {gs_draws} suppressed {}", fe.gs.suppressed - suppressed_before);
            match &tex {
                Some(t) => {
                    let (w, h, px) = r.read_rgba(t);
                    write_png(&out.join(format!("f{f:05}.png")), w, h, &px)?;
                }
                None => {
                    let _ = writeln!(log, "f{f}: display off");
                }
            }
        }
        if let Some(c) = capture.filter(|c| f >= c.at) {
            match boot.snapshot() {
                Ok(game) => {
                    let bytes = encode_sorsnap(&game, &fe.save_state(), boot.frames);
                    std::fs::write(&c.to, bytes).map_err(|e| format!("{}: {e}", c.to.display()))?;
                    println!("captured after frame {f} into {}", c.to.display());
                    if let Some(m) = boot.machine() {
                        let i = sor_machine::debug::info(m);
                        println!("place: area {:03x} door {} scene {} chapter {} {:?}", i.area, i.door, i.scene, i.chapter, i.chapter_name);
                    }
                    if let Some(t) = tex {
                        let (w, h, px) = r.read_rgba(&t);
                        write_png(&c.to.with_extension("png"), w, h, &px)?;
                    }
                    return Ok(());
                }
                Err(e) if f % 30 == 0 => println!("f{f}: no snapshot yet: {e}"),
                Err(_) => {}
            }
        }
        if boot.state != RunState::Running {
            let _ = std::fs::write(out.join("hashes.txt"), &hashes);
            let _ = std::fs::write(out.join("log.txt"), &log);
            let _ = std::fs::write(out.join("stats.txt"), &stats);
            return Err(format!("game stopped at frame {f}: {:?}", boot.state));
        }
    }
    if capture.is_some() {
        return Err("no frame allowed a snapshot".into());
    }
    if let Some(m) = boot.machine() {
        let i = sor_machine::debug::info(m);
        let _ = writeln!(log, "end: area {:03x} door {} scene {} chapter {} {:?} game time {}", i.area, i.door, i.scene, i.chapter, i.chapter_name, i.game_time);
    }
    std::fs::write(out.join("hashes.txt"), &hashes).map_err(|e| e.to_string())?;
    if let Some(h) = &stat_hook {
        eprintln!("SCENE-STATS {:?}", h.take());
        if let Some(hk) = boot.machine().and_then(|m| m.hooks.as_ref()) {
            let mut c: Vec<_> = hk.counts.iter().map(|(a, n)| (*a, *n)).collect();
            c.sort();
            eprintln!("SCENE-HOOKS {:x?} names {:?}", c, hk.names());
        }
    }
    if live_fx {
        let [pictures, draws, missing, hud, cloth] = r.live_fx_stats();
        stats.push_str(&format!("between steps: {pictures} pictures with their own effects ({draws} draws, {missing} without a texture), {hud} with their own HUD, {cloth} cloth meshes\n"));
    }
    std::fs::write(out.join("stats.txt"), &stats).map_err(|e| e.to_string())?;
    std::fs::write(out.join("log.txt"), &log).map_err(|e| e.to_string())?;
    Ok(())
}

/// `--places`: boots a scene for `frames` frames, then prints every area
/// and section the game knows and the arena fights with their chapters
/// (the values `start = AREA:DOOR:SCENE` takes).
pub fn places(scene: &Scene, disc: &DiscArgs) -> Result<(), String> {
    let (d, _) = open_disc(disc)?;
    let elf = disc.elf.as_ref().map(|p| std::fs::read(p).map_err(|e| format!("{}: {e}", p.display()))).transpose()?;
    let mut boot = Boot::new(d, elf, BootOptions::default())?;
    // The tables come with the ELF; the place names once the title has
    // loaded its messages.
    for f in 0..1100u64 {
        if let Some(m) = boot.machine() {
            let buttons = scene.presses.iter().filter(|p| p.0 <= f && f < p.0 + 6).fold(0u16, |a, p| a | p.1);
            m.plat.pads.set_input(0, sor_platform::pad::PadInput { buttons, ..Default::default() });
        }
        boot.frame();
        if boot.state != RunState::Running {
            break;
        }
    }
    let m = boot.machine().ok_or("no machine")?;
    let (areas, fights) = sor_machine::debug::catalog(m);
    for a in &areas {
        let secs: Vec<String> = a
            .sections
            .iter()
            .map(|s| format!("{}..{} (enemies {} objects {} bgm {})", s.scene, s.last.map_or("".into(), |l| l.to_string()), s.em_set, s.om_set, s.bgm))
            .collect();
        println!("area {:03x} (stage {:02x}): {}", a.area, a.stage(), secs.join(", "));
    }
    for f in &fights {
        let name = sor_machine::debug::chapter_name(m, f.chapter);
        println!("fight kind {} chapter {} {:?} raw {:x?}", f.kind, f.chapter, name, f.raw);
    }
    for c in 0..48u8 {
        println!("chapter {c}: {:?}", sor_machine::debug::chapter_name(m, c));
    }
    Ok(())
}

/// Testing (`SOR_CMD_LOG=file`): one line per command of each frame, every
/// field except native textures, which are listed as their TEX0 values
/// (compare two runs for identical GS output).
fn cmd_log(path: &std::path::Path, frame: u64, cmds: &[sor_gs::Command], mem: &sor_gs::LocalMemory) {
    use std::hash::{Hash, Hasher};
    use std::io::Write as _;
    let mut out = String::new();
    for (i, c) in cmds.iter().enumerate() {
        let line = match c {
            sor_gs::Command::Draw(d) => {
                let mut h = std::collections::hash_map::DefaultHasher::new();
                format!("{:?} {:?} {:?}", d.state, d.kind, d.vertices).hash(&mut h);
                if let Some(t) = &d.texture {
                    t.get(mem).texels.hash(&mut h);
                }
                let (mut x0, mut x1, mut y0, mut y1) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
                for v in &d.vertices { x0 = x0.min(v.x); x1 = x1.max(v.x); y0 = y0.min(v.y); y1 = y1.max(v.y); }
                let extra = if std::env::var_os("SOR_CMD_LOG_FULL").is_some() && d.vertices.len() <= 6 { format!(" {:?} v0 {:?}", d.state, d.vertices.first()) } else { String::new() };
                format!("draw {:?} n{} {:016x} x {x0}..{x1} y {y0}..{y1} sc {:?}{extra}", d.state.frame, d.vertices.len(), h.finish(), d.state.scissor)
            }
            sor_gs::Command::Native { frame, anchor, ctx } => {
                let mut c2 = (**ctx).clone();
                let mut t: Vec<String> = c2.textures.drain(..).map(|t| format!("{:x}/{:x}/{:x}/{:x}", t.tex0.0, t.clut_hash, t.tex1.0, t.clamp.0)).collect();
                t.sort();
                format!("native {frame} {anchor} {:?} tex [{}]", c2, t.join(" "))
            }
            other => {
                let mut h = std::collections::hash_map::DefaultHasher::new();
                format!("{other:?}").hash(&mut h);
                format!("other {:016x}", h.finish())
            }
        };
        out += &format!("{frame} {i} {line}\n");
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = f.write_all(out.as_bytes());
    }
}

/// One VR shot (see `SOR_VR_EYES` above).
fn vr_shot(r: &mut sor_render::Renderer, spec: &str, f: u64, out: &Path) -> Result<(), String> {
    use sor_render::{VrEye, VrView};
    let parts: Vec<&str> = spec.split(',').map(|x| x.trim()).collect();
    let num = |i: usize, d: f32| parts.get(i).and_then(|x| x.parse::<f32>().ok()).unwrap_or(d);
    let (yaw, pitch, ipd, upm) = (num(0, 0.0).to_radians(), num(1, 0.0).to_radians(), num(2, 0.064), num(3, 100.0));
    let fov_arg = parts.get(4).copied().unwrap_or("50");
    // 6th field "follow": keep the game camera's pitch (VrView::follow_pitch).
    let follow = parts.get(5).is_some_and(|x| *x == "follow");
    // First pass with the game's field of view, to learn it.
    let probe = VrView { eyes: [VrEye::default(); 2], units_per_metre: upm, follow_pitch: false, fovea: None };
    let _ = r.vr_eyes_for_test(&probe, 1.0);
    let game = r.vr_game_fov();
    eprintln!("vr f{f}: game field of view {:?} (deg: {:?})", game, game.map(|g| g.map(|a| a.to_degrees())));
    let fov = |left: bool| -> [f32; 4] {
        if fov_arg == "game" {
            return game.unwrap_or([-0.8, 0.8, 0.8, -0.8]);
        }
        let h = fov_arg.parse::<f32>().unwrap_or(50.0).to_radians();
        // A headset-like asymmetric field: wider outwards.
        if left { [-h, h * 0.9, h, -h * 1.05] } else { [-h * 0.9, h, h, -h * 1.05] }
    };
    // Head turned by yaw (around up) then pitch (around right): OpenXR
    // quaternion (x, y, z, w).
    let (cy, sy) = ((yaw / 2.0).cos(), (yaw / 2.0).sin());
    let (cp, sp) = ((pitch / 2.0).cos(), (pitch / 2.0).sin());
    let q = [cy * sp, sy * cp, -sy * sp, cy * cp];
    let right = [yaw.cos(), 0.0, -yaw.sin()];
    let eye = |s: f32, left: bool| VrEye {
        orientation: q,
        position: [right[0] * s * ipd / 2.0, 0.0, right[2] * s * ipd / 2.0],
        fov: fov(left),
    };
    let view = VrView { eyes: [eye(-1.0, true), eye(1.0, false)], units_per_metre: upm, follow_pitch: follow, fovea: None };
    // SOR_VR_FOVEA=x,y[,size,outer]: also the composited eyes with
    // foveated rendering (inset centre as tangents), and without, at
    // SOR_VR_EYE_SIZE (default 1024x1024): fNNNNN-vr-fov-L/R.png, -vr-full-L.png.
    if let Ok(fv) = std::env::var("SOR_VR_FOVEA") {
        let p: Vec<f32> = fv.split(',').filter_map(|x| x.trim().parse().ok()).collect();
        let g = |i: usize, d: f32| p.get(i).copied().unwrap_or(d);
        let fovea = sor_render::VrFovea { centre: [g(0, 0.0), g(1, 0.0)], size: g(2, 0.4), outer: g(3, 0.55) };
        let size = std::env::var("SOR_VR_EYE_SIZE")
            .ok()
            .and_then(|v| v.split_once('x').and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?))))
            .unwrap_or((1024u32, 1024u32));
        for (fo, tag) in [(Some(fovea), "fov"), (None, "full")] {
            let v = VrView { fovea: fo, ..view };
            match r.vr_frame_for_test(&v, 1.0, size) {
                Some([a, b]) => {
                    for (t, n) in [(a, "L"), (b, "R")] {
                        let (w, h, px) = r.read_rgba(&t);
                        write_png(&out.join(format!("f{f:05}-vr-{tag}-{n}.png")), w, h, &px)?;
                    }
                }
                None => eprintln!("vr f{f}: no composited eyes"),
            }
        }
    }
    match r.vr_eyes_for_test(&view, 1.0) {
        Some([a, b]) => {
            for (t, n) in [(a, "L"), (b, "R")] {
                let (w, h, px) = r.read_rgba(&t);
                write_png(&out.join(format!("f{f:05}-vr-{n}.png")), w, h, &px)?;
            }
        }
        None => eprintln!("vr f{f}: no eye pictures (can replay: {})", r.can_replay()),
    }
    sor_render::access::set_hide_hud(true);
    if let Some(t) = r.replay(1.0) {
        let (w, h, px) = r.read_rgba(&t);
        write_png(&out.join(format!("f{f:05}-vr-flat.png")), w, h, &px)?;
    }
    sor_render::access::set_hide_hud(false);
    Ok(())
}
