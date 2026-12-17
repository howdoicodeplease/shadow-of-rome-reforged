//! GPU time per part of a frame (`SOR_GPU_PROF=1`), from timestamp queries
//! written between the renderer's steps. Each mark's time is the GPU time
//! since the mark before it in the same frame, so it names the work that
//! just ran ("after X"). Frames between ticks are summed apart. Every 60
//! presented frames a table goes to stderr. Reads the timestamps back by
//! waiting for the GPU after each frame: a diagnostic, not for play.

use crate::Renderer;
use std::collections::BTreeMap;

const N: u32 = 1024;

pub(crate) struct GpuProf {
    set: gpu::QuerySet,
    resolve: gpu::Buffer,
    read: gpu::Buffer,
    labels: Vec<&'static str>,
    period: f32,
    frames: [u32; 2],
    sums: [BTreeMap<&'static str, (f64, u32)>; 2],
    totals: [f64; 2],
}

impl GpuProf {
    pub(crate) fn new(device: &gpu::Device, queue: &gpu::Queue) -> Option<GpuProf> {
        if std::env::var_os("SOR_GPU_PROF").is_none() || !device.features().contains(gpu::Features::TIMESTAMP_QUERY) {
            return None;
        }
        let set = device.create_query_set(&gpu::QuerySetDescriptor { label: Some("gpu prof"), ty: gpu::QueryType::Timestamp, count: N });
        let buf = |usage, label| device.create_buffer(&gpu::BufferDescriptor { label: Some(label), size: u64::from(N) * 8, usage, mapped_at_creation: false });
        Some(GpuProf {
            set,
            resolve: buf(gpu::BufferUsages::QUERY_RESOLVE | gpu::BufferUsages::COPY_SRC, "gpu prof resolve"),
            read: buf(gpu::BufferUsages::MAP_READ | gpu::BufferUsages::COPY_DST, "gpu prof read"),
            labels: Vec::new(),
            period: queue.get_timestamp_period(),
            frames: [0; 2],
            sums: Default::default(),
            totals: [0.0; 2],
        })
    }
}

impl Renderer {
    /// A timestamp in `enc` closing the work recorded since the last mark.
    pub(crate) fn gmark(&mut self, enc: &mut gpu::CommandEncoder, label: &'static str) {
        let Some(p) = self.gprof.as_mut() else { return };
        let i = p.labels.len() as u32;
        if i < N {
            enc.write_timestamp(&p.set, i);
            p.labels.push(label);
        }
    }

    /// [`gmark`] in an encoder of its own (no encoder at hand).
    pub(crate) fn gmark_now(&mut self, label: &'static str) {
        if self.gprof.is_none() {
            return;
        }
        let mut enc = self.device.create_command_encoder(&Default::default());
        self.gmark(&mut enc, label);
        self.queue.submit([enc.finish()]);
    }

    /// What a command is, for marks.
    pub(crate) fn gprof_label(&self, c: &sor_gs::Command) -> &'static str {
        use sor_gs::Command;
        match c {
            Command::Draw(_) => "gs draw",
            Command::MemWrite { .. } => "mem write",
            Command::MemRead(_) => "mem read",
            Command::VSync { .. } => "frame end",
            Command::Native { frame, anchor, .. } => match self.native.get(frame).and_then(|f| f.entries.get(*anchor as usize)).map(|e| &e.item) {
                Some(sor_native::Item::Models(_)) => "models",
                Some(sor_native::Item::Model(_)) => "model",
                Some(sor_native::Item::Stage(_)) => "stage",
                Some(sor_native::Item::Sprites(_)) => "sprites",
                Some(sor_native::Item::Movie(_)) => "movie",
                Some(sor_native::Item::Post(_)) => "post",
                Some(sor_native::Item::Water(_)) => "water",
                Some(sor_native::Item::Ui(_)) => "ui",
                Some(sor_native::Item::Fx(_)) => "fx",
                Some(sor_native::Item::Shadows(_)) => "shadows",
                Some(sor_native::Item::Frame(_)) => "frame op",
                None => "native (missing)",
            },
        }
    }

    /// After a presented frame: reads its marks back and adds them up.
    pub(crate) fn gprof_end(&mut self, between: bool) {
        let Some(p) = self.gprof.as_mut() else { return };
        let n = p.labels.len() as u32;
        if n < 2 {
            p.labels.clear();
            return;
        }
        let mut enc = self.device.create_command_encoder(&Default::default());
        enc.resolve_query_set(&p.set, 0..n, &p.resolve, 0);
        enc.copy_buffer_to_buffer(&p.resolve, 0, &p.read, 0, u64::from(n) * 8);
        self.queue.submit([enc.finish()]);
        p.read.map_async(gpu::MapMode::Read, .., |_| {});
        let _ = self.device.poll(gpu::PollType::wait_indefinitely());
        let ts: Vec<u64> = match p.read.slice(..).get_mapped_range() {
            Ok(d) => d[..n as usize * 8].chunks(8).map(|c| u64::from_le_bytes(c.try_into().unwrap_or_default())).collect(),
            Err(_) => Vec::new(),
        };
        p.read.unmap();
        let k = between as usize;
        let labels = std::mem::take(&mut p.labels);
        let ms = |a: u64, b: u64| b.saturating_sub(a) as f64 * f64::from(p.period) / 1e6;
        if ts.len() == n as usize {
            for i in 1..ts.len() {
                let e = p.sums[k].entry(labels[i]).or_default();
                e.0 += ms(ts[i - 1], ts[i]);
                e.1 += 1;
            }
            p.totals[k] += ms(ts[0], ts[ts.len() - 1]);
            p.frames[k] += 1;
        }
        if p.frames[0] + p.frames[1] >= 60 {
            for k in 0..2 {
                if p.frames[k] == 0 {
                    continue;
                }
                let f = f64::from(p.frames[k]);
                let mut rows: Vec<_> = std::mem::take(&mut p.sums[k]).into_iter().collect();
                rows.sort_by(|a, b| b.1 .0.total_cmp(&a.1 .0));
                let list: Vec<String> = rows.iter().filter(|r| r.1 .0 / f >= 0.01).map(|(l, (t, c))| format!("{l} {:.2} ({:.1}x)", t / f, f64::from(*c) / f)).collect();
                eprintln!(
                    "gpu prof {} over {} frames: {:.2} ms/frame marked; {}",
                    if k == 0 { "tick" } else { "between" },
                    p.frames[k],
                    p.totals[k] / f,
                    list.join(", ")
                );
                p.totals[k] = 0.0;
                p.frames[k] = 0;
            }
        }
    }
}
