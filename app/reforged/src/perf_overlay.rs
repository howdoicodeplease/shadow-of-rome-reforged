//! The performance overlay (F7, or Display > Performance overlay in the F1
//! settings): FPS, frame time, 1% low, where the frame's time goes, which
//! renderer and graphics API are drawing, and how much of the picture the
//! native renderer draws; plus an optional frame-time graph.
//!
//! The text is painted on a small [`Canvas`] with the menus' font twice a
//! second (when the numbers change), on a worker thread: at 4K it takes
//! about 5 ms, which made a game frame late every half second
//! (`SOR_OVERLAY_THREAD=0`: at once, as before). The graph's bars are drawn by a
//! shader every redraw from the newest frame times, so it scrolls smoothly
//! without repainting anything on the CPU.
//!
//! Naming: the PS2 graphics emulation runs on two worker threads, "geometry"
//! (the game's VU1 programs) and "draw setup" (the GS). It runs for every
//! frame even with native systems on, because whatever is not yet native
//! goes through it, and even what is native still passes through it with
//! drawing off so the PS2 graphics state stays exactly as the game left it.

use std::collections::HashMap;
use std::sync::mpsc;

use sor_native::items::MeshKey;
use sor_native::{Item, NativeFrame};

use crate::timing::{PerfStats, GRAPH_SAMPLES};
use crate::ui::{rgb, Canvas, Face, Fonts, Rgba, UiPass};

/// How much the overlay shows (`performance` in `display.ini`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Level {
    #[default]
    Off,
    /// FPS and frame time only.
    Fps,
    /// Adds the 1% low, CPU and GPU time.
    Compact,
    /// Everything: the frame's time by part, renderer, API, native share.
    Full,
}

impl Level {
    pub const ALL: [Level; 4] = [Level::Off, Level::Fps, Level::Compact, Level::Full];

    pub fn name(self) -> &'static str {
        match self {
            Level::Off => "off",
            Level::Fps => "fps",
            Level::Compact => "compact",
            Level::Full => "full",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Level::Off => "Off",
            Level::Fps => "FPS only",
            Level::Compact => "Compact",
            Level::Full => "Full",
        }
    }

    pub fn parse(v: &str) -> Option<Level> {
        match v.trim().to_ascii_lowercase().as_str() {
            "off" | "false" | "0" | "no" => Some(Level::Off),
            "fps" => Some(Level::Fps),
            "compact" | "on" | "true" | "1" | "yes" => Some(Level::Compact),
            "full" => Some(Level::Full),
            _ => None,
        }
    }

    /// The next level (F7).
    pub fn next(self) -> Level {
        Level::ALL[(self as usize + 1) % Level::ALL.len()]
    }
}

/// Fixed facts about how this run draws, shown on the Full level.
#[derive(Clone, Debug, Default)]
pub struct RenderInfo {
    /// "PS2 path" or "Native + PS2 path".
    pub renderer: String,
    /// The native systems that are on ("model, stage, post"), empty for none.
    pub native_systems: String,
    /// Graphics API ("Vulkan", "DirectX 12", ...).
    pub api: String,
    /// The GPU's name.
    pub gpu: String,
}

impl RenderInfo {
    /// `shared`: the device is shared with the native Vulkan or D3D12
    /// backend (`SOR_VK=1` / `SOR_DX12=1`).
    pub fn new(switches: &sor_native::Switches, backend: gpu::Backend, shared: bool, gpu: &str) -> RenderInfo {
        let on: Vec<&str> = sor_native::System::ALL
            .iter()
            .filter(|&&s| switches.get(s) == sor_native::Mode::Native)
            .map(|s| s.name())
            .collect();
        let api = match backend {
            gpu::Backend::Vulkan if shared => "Vulkan (native)",
            gpu::Backend::Vulkan => "Vulkan",
            gpu::Backend::Dx12 if shared => "DirectX 12 (native)",
            gpu::Backend::Dx12 => "DirectX 12",
        };
        RenderInfo {
            renderer: if on.is_empty() { "PS2 path".into() } else { "Native + PS2 path".into() },
            native_systems: on.join(", "),
            api: api.into(),
            gpu: gpu.into(),
        }
    }
}

/// Counts the triangles of each native frame. Meshes are sent once
/// (`uploads`) and referenced by key afterwards, so their triangle counts
/// are kept here.
#[derive(Default)]
pub struct NativeTriangles {
    model: HashMap<MeshKey, u32>,
    stage: HashMap<MeshKey, u32>,
}

impl NativeTriangles {
    pub fn count(&mut self, f: &NativeFrame) -> u64 {
        if self.model.len() + self.stage.len() > 200_000 {
            self.model.clear();
            self.stage.clear();
        }
        for (k, m) in &f.uploads {
            self.model.insert(*k, sor_native::reference::strip_indices(m).len() as u32);
        }
        for (k, m) in &f.stage_uploads {
            self.stage.insert(*k, sor_native::reference::stage_strip(m).len() as u32);
        }
        let model = |k: &MeshKey| u64::from(self.model.get(k).copied().unwrap_or(0));
        let stage = |k: &MeshKey| u64::from(self.stage.get(k).copied().unwrap_or(0));
        f.entries
            .iter()
            .map(|e| match &e.item {
                Item::Model(d) => model(&d.mesh),
                Item::Models(s) => s.draws.iter().map(|d| model(&d.mesh)).sum(),
                Item::Stage(s) => s.draws.iter().map(|d| stage(&d.mesh)).sum(),
                Item::Sprites(b) => 2 * b.sprites.len() as u64,
                Item::Movie(_) => 2,
                Item::Post(_) | Item::Frame(_) => 0,
                Item::Shadows(s) => s.casters.iter().map(|c| model(&c.draw.mesh)).sum(),
                // Particles, decals, water: counted by the fx pass, not here.
                Item::Fx(_) => 0,
                // One water path: two triangles per grid cell.
                Item::Water(w) => 2 * u64::from(w.draw.width.saturating_sub(1)) * u64::from(w.draw.rows.saturating_sub(1)),
                // About two triangles per kicked vertex pair (the lists are
                // mostly sprites).
                Item::Ui(u) => u.ops.iter().filter(|o| matches!(o.reg, 4 | 5)).count() as u64,
                Item::Hud(h) => h.recs.len() as u64,
            })
            .sum()
    }
}

/// Triangles the PS2 path draws in a frame's commands.
pub fn ps2_triangles(cmds: &[sor_gs::Command]) -> u64 {
    cmds.iter()
        .map(|c| match c {
            sor_gs::Command::Draw(d) => d.vertices.len() as u64 / 3,
            _ => 0,
        })
        .sum()
}

const BACK: Rgba = rgb(0x0b0e12, 0.74);
const EDGE: Rgba = rgb(0xffffff, 0.10);
const TEXT: Rgba = rgb(0xf2f4f7, 0.96);
const DIM: Rgba = rgb(0xa9b1bc, 0.95);
const RULE: Rgba = rgb(0xffffff, 0.12);
const GOOD: u32 = 0x6fdc8c;
const OK: u32 = 0xf2c94c;
const BAD: u32 = 0xff6b6b;

/// Green at 55 fps and up, amber from 30, red below.
fn fps_colour(fps: f32) -> Rgba {
    rgb(if fps >= 55.0 { GOOD } else if fps >= 30.0 { OK } else { BAD }, 1.0)
}

/// What the canvas was last painted from.
#[derive(Clone, PartialEq)]
struct Painted {
    serial: u64,
    level: Level,
    graph: bool,
    toast: Option<String>,
    size: (u32, u32),
}

impl Painted {
    /// The same panel but for the numbers in it.
    fn same_layout(&self, o: &Painted) -> bool {
        (self.level, self.graph, &self.toast, self.size) == (o.level, o.graph, &o.toast, o.size)
    }
}

/// Where the graph's plot sits in the window, and its scale.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Plot {
    rect: [f32; 4],
    max_ms: f32,
}

/// New numbers to paint, and what they are painted for.
struct Job {
    want: Painted,
    stats: PerfStats,
    info: RenderInfo,
    samples: Vec<f32>,
}

/// A finished panel: what it was painted for, its size, premultiplied RGBA8
/// pixels and the graph's plot.
type Panel = (Painted, u32, u32, Vec<u8>, Option<Plot>);

/// The worker that paints new numbers.
struct Worker {
    tx: mpsc::Sender<Job>,
    rx: mpsc::Receiver<Panel>,
    /// A panel is being painted (one at a time).
    busy: bool,
}

impl Worker {
    fn new() -> Option<Worker> {
        if !crate::overlay_paint::on() {
            return None;
        }
        let (tx, jobs) = mpsc::channel::<Job>();
        let (done, rx) = mpsc::channel();
        std::thread::Builder::new()
            .name("perf overlay paint".into())
            .spawn(move || {
                let fonts = Fonts::new();
                for j in jobs {
                    let w = &j.want;
                    let (c, plot) = paint(&fonts, w.size, w.level, w.graph, &j.stats, &j.info, w.toast.as_deref(), &j.samples);
                    let bytes = c.bytes();
                    if done.send((j.want, c.w, c.h, bytes, plot)).is_err() {
                        break;
                    }
                }
            })
            .ok()?;
        Some(Worker { tx, rx, busy: false })
    }
}

pub struct PerfOverlay {
    worker: Option<Worker>,
    text: UiPass,
    graph: GraphPass,
    fonts: Fonts,
    painted: Option<Painted>,
    plot: Option<Plot>,
    pub info: RenderInfo,
}

impl PerfOverlay {
    pub fn new(device: &gpu::Device, format: gpu::TextureFormat) -> PerfOverlay {
        PerfOverlay {
            worker: Worker::new(),
            text: UiPass::new(device, format),
            graph: GraphPass::new(device, format),
            fonts: Fonts::new(),
            painted: None,
            plot: None,
            info: RenderInfo::default(),
        }
    }

    /// Draws the overlay over `dst`. `samples` are the newest game-frame
    /// times in ms, oldest first. Nothing is drawn with the level off, the
    /// graph off and no `toast`.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        device: &gpu::Device,
        queue: &gpu::Queue,
        enc: &mut gpu::CommandEncoder,
        dst: &gpu::TextureView,
        size: (u32, u32),
        level: Level,
        graph: bool,
        stats: &PerfStats,
        samples: &[f32],
        toast: Option<&str>,
    ) {
        if level == Level::Off && !graph && toast.is_none() {
            return;
        }
        let want = Painted { serial: stats.serial, level, graph, toast: toast.map(str::to_owned), size };
        let margin = margin(size);
        let place = |mut p: Plot| {
            p.rect[0] += margin as f32;
            p.rect[1] += margin as f32;
            p
        };
        // The worker's panel, if it is still for the layout shown.
        let mut gone = false;
        if let Some(w) = self.worker.as_mut().filter(|w| w.busy) {
            match w.rx.try_recv() {
                Ok((of, pw, ph, bytes, plot)) => {
                    w.busy = false;
                    if self.painted.as_ref().is_some_and(|p| p.same_layout(&of) && p.serial <= of.serial) {
                        self.text.upload_bytes(device, queue, pw, ph, &bytes, margin, margin);
                        self.plot = plot.map(place);
                        self.painted = Some(of);
                    }
                }
                Err(mpsc::TryRecvError::Empty) => {}
                Err(mpsc::TryRecvError::Disconnected) => gone = true,
            }
        }
        if gone {
            self.worker = None;
        }
        if self.painted.as_ref() != Some(&want) {
            // Only the numbers are new: painted on the worker, the panel
            // shown stays until then. A new layout is painted at once.
            let numbers_only = self.painted.as_ref().is_some_and(|p| p.same_layout(&want));
            match self.worker.as_mut().filter(|_| numbers_only) {
                Some(w) if w.busy => {}
                Some(w) => {
                    let job = Job { want, stats: stats.clone(), info: self.info.clone(), samples: samples.to_vec() };
                    w.busy = w.tx.send(job).is_ok();
                    if !w.busy {
                        self.worker = None;
                    }
                }
                None => {
                    let (canvas, plot) = paint(&self.fonts, size, level, graph, stats, &self.info, toast, samples);
                    self.text.upload(device, queue, &canvas, margin, margin);
                    self.plot = plot.map(place);
                    self.painted = Some(want);
                }
            }
        }
        self.text.draw(queue, enc, dst, size, 0.0);
        if let Some(p) = self.plot {
            self.graph.draw(queue, enc, dst, size, p, samples);
        }
    }
}

fn scale_for(size: (u32, u32)) -> f32 {
    (size.1 as f32 / 1080.0).clamp(0.7, 2.5)
}

fn margin(size: (u32, u32)) -> u32 {
    (12.0 * scale_for(size)).round() as u32
}

/// Paints the panel (and the graph's frame) for `size`; returns the
/// canvas and where the graph's plot is inside it.
#[allow(clippy::too_many_arguments)]
fn paint(
    fonts: &Fonts,
    size: (u32, u32),
    level: Level,
    graph: bool,
    s: &PerfStats,
    info: &RenderInfo,
    toast: Option<&str>,
    samples: &[f32],
) -> (Canvas, Option<Plot>) {
    let k = scale_for(size);
    let pad = 12.0 * k;
    let row = 22.0 * k;
    let fs = 16.0 * k;
    let small = 13.5 * k;
    let width = match level {
        Level::Off | Level::Fps => 190.0,
        Level::Compact => 250.0,
        Level::Full => 330.0,
    } * k;
    let width = if graph { width.max(300.0 * k) } else { width };
    // The toast may hold several lines (online: status and chat).
    let width = match toast {
        Some(t) => t.lines().fold(width, |w, l| w.max(Canvas::measure(fonts, Face::Belleza, fs, l) + 2.0 * pad)),
        None => width,
    };

    // Rows: (label, value, value colour); None = a rule; an empty value is
    // a sub-heading in the dim colour.
    let mut rows: Vec<Option<(String, String, Rgba)>> = Vec::new();
    let ms = |v: f32| format!("{v:.1} ms");
    if matches!(level, Level::Compact | Level::Full) {
        rows.push(Some(("Game (logic)".into(), format!("{:.0} FPS", s.game_fps), fps_colour(s.game_fps))));
        rows.push(Some(("1% / 0.1% low (game)".into(), format!("{:.0} / {:.0} FPS", s.low1_fps, s.low01_fps), fps_colour(s.low01_fps))));
        rows.push(Some(("1% / 0.1% low (shown)".into(), format!("{:.0} / {:.0} FPS", s.shown_low1_fps, s.shown_low01_fps), fps_colour(s.shown_low01_fps))));
        rows.push(Some(("Missed ticks (20 s)".into(), format!("{}", s.missed_ticks), if s.missed_ticks == 0 { TEXT } else { fps_colour(30.0) })));
        rows.push(Some(("CPU (game)".into(), ms(s.sim_ms), TEXT)));
        let gpu = match s.gpu_ms {
            Some(g) => ms(g),
            None => "n/a".into(),
        };
        rows.push(Some(("GPU".into(), gpu, TEXT)));
    }
    if level == Level::Full {
        rows.push(None);
        rows.push(Some(("Render thread".into(), ms(s.render_ms), TEXT)));
        rows.push(Some(("PS2 graphics hand-off".into(), ms(s.handoff_ms), TEXT)));
        // The worker threads read the game's PS2 packets (textures, state);
        // emulation proper is the VU1 runs and GS draws counted below.
        rows.push(Some(("PS2 packets: VIF1 read".into(), ms(s.vu1_ms), TEXT)));
        rows.push(Some(("PS2 packets: GIF read".into(), ms(s.gs_ms), TEXT)));
        rows.push(Some(("VU1 programs run".into(), format!("{:.1}/frame", s.vu1_runs), TEXT)));
        rows.push(Some(("GS model draws".into(), format!("{:.1}/frame", s.gs_draws), TEXT)));
        rows.push(Some(("Present + wait".into(), ms(s.present_ms), TEXT)));
        rows.push(None);
        rows.push(Some(("Renderer".into(), info.renderer.clone(), TEXT)));
        rows.push(Some(("API".into(), info.api.clone(), TEXT)));
        if !info.gpu.is_empty() {
            rows.push(Some((info.gpu.clone(), String::new(), DIM)));
        }
        let native = match s.native_share {
            Some(n) => format!("{:.0}% of triangles", n * 100.0),
            None if info.native_systems.is_empty() => "off".into(),
            None => "--".into(),
        };
        rows.push(Some(("Native".into(), native, TEXT)));
        if !info.native_systems.is_empty() {
            rows.push(Some((info.native_systems.clone(), String::new(), DIM)));
        }
    }

    let head = if level != Level::Off { 34.0 * k } else { 0.0 };
    let toast_h = toast.map_or(0.0, |t| row * t.lines().count().max(1) as f32);
    let rows_h: f32 = rows.iter().map(|r| if r.is_some() { row } else { 9.0 * k }).sum();
    let panel_h = if level == Level::Off && toast.is_none() { 0.0 } else { pad + toast_h + head + rows_h + pad * 0.6 };
    let gap = if panel_h > 0.0 { 8.0 * k } else { 0.0 };
    let graph_h = if graph { 104.0 * k } else { 0.0 };
    let h = panel_h + if graph { gap + graph_h } else { 0.0 };
    let mut c = Canvas::new(width.ceil() as u32, h.ceil().max(1.0) as u32);
    let r = 8.0 * k;

    if panel_h > 0.0 {
        c.rrect(0.0, 0.0, width, panel_h, r, BACK);
        c.rrect_line(0.0, 0.0, width, panel_h, r, 1.0, EDGE);
        let mut y = pad;
        if let Some(t) = toast {
            for (i, l) in t.lines().enumerate() {
                c.text(fonts, Face::Belleza, fs, pad, y + fs + row * i as f32, l, TEXT);
            }
            y += toast_h;
        }
        if level != Level::Off {
            // The headline: FPS large, frame time beside it.
            let big = 30.0 * k;
            let fps = if s.serial == 0 { "--".to_string() } else { format!("{:.0}", s.fps) };
            let w = c.text(fonts, Face::Belleza, big, pad, y + big * 0.85, &fps, fps_colour(s.fps));
            c.text(fonts, Face::Belleza, fs, pad + w + 6.0 * k, y + big * 0.85, "FPS", DIM);
            c.text_right(fonts, Face::Belleza, fs * 1.1, width - pad, y + big * 0.85, &ms(s.frame_ms), TEXT);
            y += head;
        }
        for rw in &rows {
            match rw {
                None => {
                    c.rect(pad, y + 4.0 * k, width - 2.0 * pad, 1.0, RULE);
                    y += 9.0 * k;
                }
                Some((l, v, col)) => {
                    if v.is_empty() {
                        c.text(fonts, Face::Belleza, small, pad, y + fs, l, *col);
                    } else {
                        c.text(fonts, Face::Belleza, fs, pad, y + fs, l, DIM);
                        c.text_right(fonts, Face::Belleza, fs, width - pad, y + fs, v, *col);
                    }
                    y += row;
                }
            }
        }
    }

    let plot = graph.then(|| {
        let top = panel_h + gap;
        c.rrect(0.0, top, width, graph_h, r, BACK);
        c.rrect_line(0.0, top, width, graph_h, r, 1.0, EDGE);
        let title_y = top + pad + small * 0.8;
        c.text(fonts, Face::Belleza, small, pad, title_y, "Frame time", DIM);
        let worst = samples.iter().copied().fold(0.0f32, f32::max);
        c.text_right(fonts, Face::Belleza, small, width - pad, title_y, &format!("worst {worst:.1} ms"), DIM);
        // Scale: 0-50 ms (60 and 30 fps lines), wider when frames are slower.
        let max_ms = if worst > 50.0 { 100.0 } else { 50.0 };
        let label_w = Canvas::measure(fonts, Face::Belleza, small, "33.3");
        let px = pad;
        let py = title_y + 7.0 * k;
        let pw = width - 2.0 * pad - label_w - 6.0 * k;
        let ph = top + graph_h - pad * 0.7 - py;
        for ms in [16.7f32, 33.3] {
            let ly = py + ph * (1.0 - ms / max_ms);
            c.text(fonts, Face::Belleza, small * 0.9, px + pw + 5.0 * k, ly + small * 0.32, &format!("{ms}"), DIM);
        }
        Plot { rect: [px, py, pw, ph], max_ms }
    });
    (c, plot)
}

/// The graph's bars, drawn from a uniform holding the frame times.
struct GraphPass {
    pipeline: gpu::RenderPipeline,
    buffer: gpu::Buffer,
    bind: gpu::BindGroup,
}

/// Header (plot rect, then max ms, sample count, two unused) and the
/// samples, four to a vec4.
const GRAPH_WORDS: usize = 8 + GRAPH_SAMPLES;

impl GraphPass {
    fn new(device: &gpu::Device, format: gpu::TextureFormat) -> GraphPass {
        let shader = device.create_shader_module(gpu::ShaderModuleDescriptor {
            label: Some("perf graph"),
            source: gpu::ShaderSource::Wgsl(GRAPH_WGSL.into()),
        });
        let layout = device.create_bind_group_layout(&gpu::BindGroupLayoutDescriptor {
            label: Some("perf graph"),
            entries: &[gpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: gpu::ShaderStages::FRAGMENT,
                ty: gpu::BindingType::Buffer {
                    ty: gpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let buffer = device.create_buffer(&gpu::BufferDescriptor {
            label: Some("perf graph"),
            size: (GRAPH_WORDS * 4) as u64,
            usage: gpu::BufferUsages::UNIFORM | gpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind = device.create_bind_group(&gpu::BindGroupDescriptor {
            label: Some("perf graph"),
            layout: &layout,
            entries: &[gpu::BindGroupEntry { binding: 0, resource: buffer.as_entire_binding() }],
        });
        let pl = device.create_pipeline_layout(&gpu::PipelineLayoutDescriptor {
            label: Some("perf graph"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&gpu::RenderPipelineDescriptor {
            label: Some("perf graph"),
            layout: Some(&pl),
            vertex: gpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(gpu::FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(gpu::ColorTargetState {
                    format,
                    blend: Some(gpu::BlendState::ALPHA_BLENDING),
                    write_mask: gpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        GraphPass { pipeline, buffer, bind }
    }

    fn draw(
        &self,
        queue: &gpu::Queue,
        enc: &mut gpu::CommandEncoder,
        dst: &gpu::TextureView,
        size: (u32, u32),
        plot: Plot,
        samples: &[f32],
    ) {
        let words = graph_words(plot, samples);
        let bytes: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
        queue.write_buffer(&self.buffer, 0, &bytes);
        let [x, y, w, h] = plot.rect;
        let x0 = (x.max(0.0) as u32).min(size.0);
        let y0 = (y.max(0.0) as u32).min(size.1);
        let w = (w.ceil() as u32).min(size.0 - x0);
        let h = (h.ceil() as u32).min(size.1 - y0);
        if w == 0 || h == 0 {
            return;
        }
        let mut pass = enc.begin_render_pass(&gpu::RenderPassDescriptor {
            label: Some("perf graph"),
            color_attachments: &[Some(gpu::RenderPassColorAttachment {
                view: dst,
                depth_slice: None,
                resolve_target: None,
                ops: gpu::Operations { load: gpu::LoadOp::Load, store: gpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bind, &[]);
        pass.set_scissor_rect(x0, y0, w, h);
        pass.draw(0..3, 0..1);
    }
}

/// The graph's uniform: rect, max ms and count as f32, then the samples
/// right-aligned (newest at the right edge, zeros before the oldest).
fn graph_words(plot: Plot, samples: &[f32]) -> [f32; GRAPH_WORDS] {
    let mut w = [0.0f32; GRAPH_WORDS];
    w[..4].copy_from_slice(&plot.rect);
    w[4] = plot.max_ms;
    w[5] = GRAPH_SAMPLES as f32;
    let n = samples.len().min(GRAPH_SAMPLES);
    let src = &samples[samples.len() - n..];
    w[8 + GRAPH_SAMPLES - n..].copy_from_slice(src);
    w
}

const GRAPH_WGSL: &str = r#"
struct Graph {
    rect: vec4<f32>,
    head: vec4<f32>,
    samples: array<vec4<f32>, 60>,
};
@group(0) @binding(0) var<uniform> g: Graph;
@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let x = f32((i << 1u) & 2u);
    let y = f32(i & 2u);
    return vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
}
fn sample(i: u32) -> f32 {
    return g.samples[i / 4u][i % 4u];
}
@fragment
fn fs(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> {
    let q = (p.xy - g.rect.xy) / g.rect.zw;
    if (q.x < 0.0 || q.y < 0.0 || q.x >= 1.0 || q.y >= 1.0) {
        return vec4<f32>(0.0);
    }
    let max_ms = g.head.x;
    let n = u32(g.head.y);
    // The slowest frame within the last 3 pixels, so a one-frame spike
    // stays visible however narrow a bar is.
    let i1 = min(u32(q.x * f32(n)), n - 1u);
    let back = 3.0 / g.rect.z;
    let i0 = min(u32(max(q.x - back, 0.0) * f32(n)), i1);
    var v = 0.0;
    for (var i = i0; i <= i1; i = i + 1u) {
        v = max(v, sample(i));
    }
    // Height of this pixel row in ms, from the bottom.
    let at = (1.0 - q.y) * max_ms;
    let px_ms = max_ms / g.rect.w;
    // 60 and 30 fps guide lines.
    let guide = abs(at - 16.6667) < px_ms * 0.6 || abs(at - 33.3333) < px_ms * 0.6;
    if (v > 0.0 && at <= v) {
        var c = vec3<f32>(0.435, 0.863, 0.549);
        if (v > 34.0) {
            c = vec3<f32>(1.0, 0.42, 0.42);
        } else if (v > 17.5) {
            c = vec3<f32>(0.949, 0.788, 0.298);
        }
        // Brighter at the bar's top edge.
        let top = select(0.85, 1.0, v - at < px_ms * 2.0);
        return vec4<f32>(c * top, 0.92);
    }
    if (guide) {
        return vec4<f32>(1.0, 1.0, 1.0, 0.28);
    }
    return vec4<f32>(1.0, 1.0, 1.0, 0.04);
}
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn graph_shader_parses() {
        let m = naga::front::wgsl::parse_str(GRAPH_WGSL).expect("graph shader");
        assert!(!m.entry_points.is_empty());
        // 60 vec4s hold the samples.
        assert_eq!(GRAPH_SAMPLES, 240);
    }

    #[test]
    fn levels_round_trip_and_cycle() {
        for l in Level::ALL {
            assert_eq!(Level::parse(l.name()), Some(l));
        }
        assert_eq!(Level::parse("true"), Some(Level::Compact));
        assert_eq!(Level::Full.next(), Level::Off);
    }

    #[test]
    fn samples_are_right_aligned() {
        let p = Plot { rect: [1.0, 2.0, 3.0, 4.0], max_ms: 50.0 };
        let w = graph_words(p, &[10.0, 20.0]);
        assert_eq!(w[GRAPH_WORDS - 1], 20.0);
        assert_eq!(w[GRAPH_WORDS - 2], 10.0);
        assert_eq!(w[8], 0.0);
        let many: Vec<f32> = (0..500).map(|i| i as f32).collect();
        assert_eq!(graph_words(p, &many)[8], 260.0);
    }

    #[test]
    fn worker_paints_the_same_panel() {
        let Some(w) = Worker::new() else { return };
        let (stats, info, samples) = (sample_stats(), sample_info(), vec![16.7, 21.0, 16.6]);
        let want = Painted { serial: 3, level: Level::Compact, graph: true, toast: None, size: (1920, 1080) };
        let job = Job { want: want.clone(), stats: stats.clone(), info: info.clone(), samples: samples.clone() };
        assert!(w.tx.send(job).is_ok());
        let (of, pw, ph, bytes, plot) = w.rx.recv_timeout(std::time::Duration::from_secs(20)).expect("worker answers");
        let (c, p) = paint(&Fonts::new(), want.size, want.level, want.graph, &stats, &info, None, &samples);
        assert!(of == want);
        assert_eq!((pw, ph), (c.w, c.h));
        assert!(bytes == c.bytes(), "the same pixels");
        assert_eq!(plot, p);
    }

    #[test]
    fn only_new_numbers_keep_the_layout() {
        let a = Painted { serial: 3, level: Level::Compact, graph: true, toast: None, size: (1920, 1080) };
        assert!(a.same_layout(&Painted { serial: 4, ..a.clone() }));
        assert!(!a.same_layout(&Painted { graph: false, ..a.clone() }));
        assert!(!a.same_layout(&Painted { size: (3840, 2160), ..a.clone() }));
        assert!(!a.same_layout(&Painted { toast: Some("x".into()), ..a.clone() }));
    }

    fn sample_stats() -> PerfStats {
        PerfStats {
            serial: 3,
            fps: 59.8,
            frame_ms: 16.7,
            game_fps: 59.8,
            low1_fps: 52.3,
            low01_fps: 41.0,
            missed_ticks: 2,
            shown_low1_fps: 50.1,
            shown_low01_fps: 40.2,
            sim_ms: 4.2,
            handoff_ms: 0.3,
            vu1_ms: 1.4,
            gs_ms: 0.9,
            vu1_runs: 0.0,
            gs_draws: 0.0,
            render_ms: 2.6,
            gpu_ms: Some(3.1),
            present_ms: 0.4,
            redraws: 60.0,
            native_share: Some(0.34),
        }
    }

    fn sample_info() -> RenderInfo {
        RenderInfo {
            renderer: "Native + PS2 path".into(),
            native_systems: "movie, model, stage, post".into(),
            api: "Vulkan (native)".into(),
            gpu: "NVIDIA GeForce RTX 4070".into(),
        }
    }

    fn sample_frames() -> Vec<f32> {
        (0..GRAPH_SAMPLES)
            .map(|i| match i {
                60 => 41.0,
                61..=63 => 24.0,
                150 => 33.0,
                _ => 16.0 + ((i * 7919) % 13) as f32 * 0.12,
            })
            .collect()
    }

    #[test]
    fn every_level_paints_inside_its_canvas() {
        let f = Fonts::new();
        let s = sample_stats();
        for size in [(1280, 720), (1920, 1080), (3840, 2160)] {
            for l in Level::ALL {
                for graph in [false, true] {
                    let (c, plot) = paint(&f, size, l, graph, &s, &sample_info(), None, &sample_frames());
                    assert!(c.w < size.0 / 2 && c.h < size.1, "{l:?} {graph} {size:?}: {}x{}", c.w, c.h);
                    if let Some(p) = plot {
                        assert!(p.rect[2] > 100.0 && p.rect[1] + p.rect[3] <= c.h as f32);
                    }
                }
            }
        }
    }

    /// Draws each level over a game screenshot with the real passes (on a
    /// software adapter if that is all there is) and writes PNGs for a
    /// look: `PERF_OVERLAY_SHOTS=dir BACKGROUND=png cargo test -p reforged
    /// perf_overlay_screenshots -- --ignored`.
    #[test]
    #[ignore]
    fn perf_overlay_screenshots() {
        let dir = std::path::PathBuf::from(std::env::var("PERF_OVERLAY_SHOTS").expect("PERF_OVERLAY_SHOTS"));
        std::fs::create_dir_all(&dir).unwrap();
        let (bw, bh, back) = match std::env::var("BACKGROUND") {
            Ok(p) => {
                let dec = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(p).unwrap()));
                let mut r = dec.read_info().unwrap();
                let mut buf = vec![0; r.output_buffer_size().unwrap()];
                let info = r.next_frame(&mut buf).unwrap();
                let rgba: Vec<u8> = match info.color_type {
                    png::ColorType::Rgb => buf.chunks(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect(),
                    _ => buf[..(info.width * info.height * 4) as usize].to_vec(),
                };
                (info.width, info.height, rgba)
            }
            Err(_) => (1920, 1080, vec![60; 1920 * 1080 * 4]),
        };
let (device, queue) = gpu::open(&Default::default()).expect("device");
        let format = gpu::TextureFormat::Rgba8Unorm;
        let mut ov = PerfOverlay::new(&device, format);
        ov.info = sample_info();
        let frames = sample_frames();
        let cases: [(&str, Level, bool, Option<&str>); 5] = [
            ("fps", Level::Fps, false, None),
            ("compact", Level::Compact, false, None),
            ("full", Level::Full, false, None),
            ("full-graph", Level::Full, true, None),
            ("graph-only", Level::Off, true, None),
        ];
        for (name, level, graph, toast) in cases {
            let tex = device.create_texture(&gpu::TextureDescriptor {
                label: None,
                size: gpu::Extent3d { width: bw, height: bh, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: gpu::TextureDimension::D2,
                format,
                usage: gpu::TextureUsages::RENDER_ATTACHMENT | gpu::TextureUsages::COPY_SRC | gpu::TextureUsages::COPY_DST,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            queue.write_texture(
                tex.as_image_copy(),
                &back,
                gpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(bw * 4), rows_per_image: Some(bh) },
                tex.size(),
            );
            let view = tex.create_view(&Default::default());
            let mut enc = device.create_command_encoder(&Default::default());
            ov.painted = None;
            ov.draw(&device, &queue, &mut enc, &view, (bw, bh), level, graph, &sample_stats(), &frames, toast);
            let row = (bw * 4).div_ceil(256) * 256;
            let out = device.create_buffer(&gpu::BufferDescriptor {
                label: None,
                size: u64::from(row * bh),
                usage: gpu::BufferUsages::COPY_DST | gpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            enc.copy_texture_to_buffer(
                tex.as_image_copy(),
                gpu::TexelCopyBufferInfo {
                    buffer: &out,
                    layout: gpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(bh) },
                },
                tex.size(),
            );
            queue.submit([enc.finish()]);
            out.map_async(gpu::MapMode::Read, .., |_| {});
            let _ = device.poll(gpu::PollType::wait_indefinitely());
            let data = out.slice(..).get_mapped_range().unwrap();
            let mut px = Vec::with_capacity((bw * bh * 4) as usize);
            for y in 0..bh {
                px.extend_from_slice(&data[(y * row) as usize..(y * row + bw * 4) as usize]);
            }
            let f = std::fs::File::create(dir.join(format!("{name}.png"))).unwrap();
            let mut enc = png::Encoder::new(std::io::BufWriter::new(f), bw, bh);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            enc.write_header().unwrap().write_image_data(&px).unwrap();
        }
    }
}
