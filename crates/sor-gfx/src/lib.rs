//! Graphics front end: from the platform layer's captured output to GS draw
//! commands.
//!
//! The platform layer (`sor-platform::hw`) carries out every DMA transfer the
//! game starts and keeps the payload as a [`DmaPacket`], plus a log of
//! register writes. This crate is the bridge to the renderer:
//!
//! - VIF1 packets go through the native VU1 stage (`sor-vu1`), which runs the
//!   game's microprograms as Rust ports and hands back GIF data (PATH1 from
//!   `XGKICK`, PATH2 from `DIRECT`).
//! - GIF channel packets are PATH3.
//! - Writes to the GS privileged registers (0x1200_0000..) update the display
//!   setup that presenting reads.
//!
//! The GS model (`sor-gs`) assembles primitives into [`Command`]s that
//! `sor-render` draws. Nothing here touches the simulation: `sor-sim` must
//! not depend on graphics crates, and this crate only reads what the
//! platform layer already captured.

#![forbid(unsafe_code)]

use std::collections::BTreeMap;

pub mod native;
pub mod pipeline;
pub mod record;

pub use pipeline::{Frame, Pipeline};

use sor_gs::{Command, Gs, PrivRegs};
use sor_platform::hw::{Channel, DmaPacket, GS_PRIV_BASE};
use sor_vu1::{Output, ProgramTable, Vif1};

/// GS privileged register offsets from [`GS_PRIV_BASE`].
pub mod priv_reg {
    pub const PMODE: u32 = 0x0000;
    pub const SMODE1: u32 = 0x0010;
    pub const SMODE2: u32 = 0x0020;
    pub const DISPFB1: u32 = 0x0070;
    pub const DISPLAY1: u32 = 0x0080;
    pub const DISPFB2: u32 = 0x0090;
    pub const DISPLAY2: u32 = 0x00a0;
    pub const BGCOLOR: u32 = 0x00e0;
    pub const CSR: u32 = 0x1000;
}

/// Counters for things the front end could not handle, so gaps show up in
/// logs and tests instead of as silently missing geometry.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Stats {
    pub vif1_packets: u64,
    pub gif_packets: u64,
    /// VU1 program starts with no native port, by code hash.
    pub unsupported_vu1: BTreeMap<u64, u64>,
    /// Packets on channels the renderer does not consume (counted by name).
    pub ignored: BTreeMap<&'static str, u64>,
    /// VU1 program runs so far (`Vif1::runs`).
    pub vu1_runs: u64,
    /// Draws the GS model made so far (`Gs::draws_made`).
    pub gs_draws: u64,
}

/// The GS plus the VIF1/VU1 stage in front of it.
pub struct Frontend {
    pub gs: Gs,
    pub vif1: Vif1,
    /// When VU1 may stay off (see [`native::Vu1Gate`]).
    pub vu1_gate: native::Vu1Gate,
    pub stats: Stats,
    /// Input being recorded (see `record`).
    recorder: Option<record::Recorder>,
    /// Native renderer claims (empty unless native systems are on).
    pub native: native::NativeRouting,
    /// Profiling (`SOR_VU1_PROF`): GS feed (count, ns) for
    /// [path1/2 kept, path1/2 owned, path3 kept, path3 owned].
    pub gs_prof: Option<[(u64, u64); 4]>,
    prof_frames: u64,
    prof_vu1_ns: u64,
    /// Timing (`SOR_PS2_TIME`): ns in VIF1/VU1 (routed packets) and in
    /// `submit` overall, reported every 60 frames.
    times: Option<(u64, u64, u64)>,
}

impl Frontend {
    /// `programs` names the game's VU1 microcode (hashes of the code taken
    /// from the user's own ELF at start-up; see [`ProgramTable::register`]).
    pub fn new(programs: ProgramTable) -> Self {
        let recorder = record::Recorder::from_env(&programs);
        let mut vif1 = Vif1::new(programs);
        vif1.free_unpacks_none = sor_native::declared::at_mark();
        Frontend {
            gs: Gs::new(),
            vif1,
            vu1_gate: native::Vu1Gate::default(),
            stats: Stats::default(),
            recorder,
            native: native::NativeRouting::default(),
            gs_prof: std::env::var_os("SOR_VU1_PROF").map(|_| [(0, 0); 4]),
            prof_frames: 0,
            prof_vu1_ns: 0,
            times: std::env::var_os("SOR_PS2_TIME").map(|_| (0, 0, 0)),
        }
    }

    /// Runs captured DMA transfers in the order they finished.
    pub fn submit(&mut self, packets: &[DmaPacket]) {
        let t0 = self.times.is_some().then(std::time::Instant::now);
        self.submit_inner(packets);
        if let (Some(t), Some(x)) = (t0, self.times.as_mut()) {
            x.1 += t.elapsed().as_nanos() as u64;
        }
    }

    fn submit_inner(&mut self, packets: &[DmaPacket]) {
        for p in packets {
            if p.chunks.is_empty() {
                self.submit_one(p.channel, &p.data);
            } else {
                self.submit_routed(p);
            }
        }
    }

    /// A transfer with chunk tags (native tracking on): owned data goes
    /// through with draws off and the item's mark in its place.
    fn submit_routed(&mut self, p: &DmaPacket) {
        match p.channel {
            Channel::Vif1 => {
                if let Some(r) = self.recorder.as_mut() {
                    r.vif1(&p.data);
                }
                self.stats.vif1_packets += 1;
                let native = &self.native;
                let t_vu = self.times.is_some().then(std::time::Instant::now);
                let active = native.active(p);
                self.vif1.programs_off = self.vu1_gate.off() && active;
                self.vif1.kept_calls_ok = self.vu1_gate.calls_left();
                let outs = self.vif1.feed_owned_free(&p.data, &mut |at| native.vif_owned(p, at), &mut |at| native.vif_free(p, at));
                let kept: usize = outs.iter().map(|(at, o)| match o {
                    Output::Path1(g) if !native.vif_owned(p, *at) => g.len(),
                    _ => 0,
                }).sum();
                self.vu1_gate.note(active, kept, std::mem::take(&mut self.vif1.kept_calls));
                if let (Some(t), Some(x)) = (t_vu, self.times.as_mut()) {
                    x.0 += t.elapsed().as_nanos() as u64;
                }
                let mut own: Option<((u64, u32), bool)> = None;
                // Items left out of the capture whole: their marks go
                // where they were, before the data that follows.
                let mut skipped = self.native.skipped(p).into_iter().peekable();
                for (at, out) in outs {
                    while let Some((_, o)) = skipped.next_if(|s| s.0 <= at) {
                        self.mark_skipped(o);
                    }
                    let owned = self.native.vif_owner(p, at);
                    let t0 = self.gs_prof.is_some().then(std::time::Instant::now);
                    if let Some((o, true)) = owned {
                        self.gs.mark_native(o.frame, o.anchor.0);
                        if let Some(t) = sor_native::declared::at_mark_textures(o.frame, o.anchor.0) {
                            self.gs.resolve_declared(&t.tex0s, t.own_sampler, t.env_tex, &t.regs, t.regs_before);
                        }
                    }
                    // A declared item that carries its own state: its
                    // packets are nothing for the GS.
                    if let Some((o, _)) = owned {
                        let key = (o.frame, o.anchor.0);
                        let skip = match own {
                            Some((k, v)) if k == key => v,
                            _ => {
                                let v = sor_native::declared::at_mark_textures(key.0, key.1).is_some();
                                own = Some((key, v));
                                v
                            }
                        };
                        if skip && self.native.vif_free(p, at) {
                            // Its image transfers still reach GS memory.
                            if let Output::Path1(g) | Output::Skim(g) | Output::Path2(g) = &out {
                                let path = if matches!(out, Output::Path2(_)) { 2 } else { 1 };
                                if !g.is_empty() {
                                    // The pixels of an upload whose header
                                    // came before go through as they are.
                                    let inside = self.gs.paths[path].nloop > 0;
                                    let u = (!inside).then(|| sor_gs::gif::transfers_only(g)).flatten().unwrap_or_else(|| g.clone());
                                    if !u.is_empty() {
                                        self.gs.draws_enabled = false;
                                        self.gs.feed_path(path, &u);
                                        self.gs.draws_enabled = true;
                                    }
                                }
                            }
                            continue;
                        }
                    }
                    self.gs.draws_enabled = owned.is_none();
                    match out {
                        Output::Path1(g) => self.gs.feed_path(1, &g),
                        Output::Skim(g) => {
                            self.gs.skim = true;
                            self.gs.feed_path(1, &g);
                            self.gs.skim = false;
                        }
                        // A skipped owned call (`Vif1::feed_owned_free`).
                        Output::Path2(g) if g.is_empty() && owned.is_some() => self.gs.virtual_kick(),
                        Output::Path2(g) => self.gs.feed_path(2, &g),
                        Output::Unsupported { hash, .. } => {
                            *self.stats.unsupported_vu1.entry(hash).or_default() += 1;
                        }
                    }
                    if let (Some(t0), Some(g)) = (t0, self.gs_prof.as_mut()) {
                        let o = owned.is_some() as usize;
                        g[o].0 += 1;
                        g[o].1 += t0.elapsed().as_nanos() as u64;
                    }
                    self.gs.draws_enabled = true;
                }
                for (_, o) in skipped {
                    self.mark_skipped(o);
                }
            }
            Channel::Gif => {
                if let Some(r) = self.recorder.as_mut() {
                    r.gif(&p.data);
                }
                self.stats.gif_packets += 1;
                for route in self.native.route_gif(p) {
                    match route {
                        native::Route::Mark(o) => {
                            self.gs.mark_native(o.frame, o.anchor.0);
                            if let Some(t) = sor_native::declared::at_mark_textures(o.frame, o.anchor.0) {
                                self.gs.resolve_declared(&t.tex0s, t.own_sampler, t.env_tex, &t.regs, t.regs_before);
                            }
                        }
                        native::Route::Feed { range, draws } => {
                            let t0 = self.gs_prof.is_some().then(std::time::Instant::now);
                            self.gs.draws_enabled = draws;
                            self.gs.feed_path(3, &p.data[range]);
                            self.gs.draws_enabled = true;
                            if let (Some(t0), Some(g)) = (t0, self.gs_prof.as_mut()) {
                                let o = 2 + !draws as usize;
                                g[o].0 += 1;
                                g[o].1 += t0.elapsed().as_nanos() as u64;
                            }
                        }
                    }
                }
            }
            other => self.submit_one(other, &p.data),
        }
    }

    /// The mark of an item the capture left out whole, the first time.
    fn mark_skipped(&mut self, o: sor_native::ownership::Owner) {
        if self.native.place(o) {
            self.gs.mark_native(o.frame, o.anchor.0);
            if let Some(t) = sor_native::declared::at_mark_textures(o.frame, o.anchor.0) {
                self.gs.resolve_declared(&t.tex0s, t.own_sampler, t.env_tex, &t.regs, t.regs_before);
            }
        }
    }

    /// Runs one transfer's payload as delivered to `channel`'s peripheral.
    pub fn submit_one(&mut self, channel: Channel, data: &[u8]) {
        match channel {
            Channel::Vif1 => {
                if let Some(r) = self.recorder.as_mut() {
                    r.vif1(data);
                }
                self.stats.vif1_packets += 1;
                for out in self.vif1.feed(data) {
                    match out {
                        Output::Path1(g) | Output::Skim(g) => self.gs.feed_path(1, &g),
                        Output::Path2(g) => self.gs.feed_path(2, &g),
                        Output::Unsupported { hash, .. } => {
                            *self.stats.unsupported_vu1.entry(hash).or_default() += 1;
                        }
                    }
                }
            }
            Channel::Gif => {
                if let Some(r) = self.recorder.as_mut() {
                    r.gif(data);
                }
                self.stats.gif_packets += 1;
                self.gs.feed_path(3, data);
            }
            other => {
                *self.stats.ignored.entry(channel_name(other)).or_default() += 1;
            }
        }
    }

    /// Applies register writes from the platform layer's log (physical
    /// addresses). Only the GS privileged registers matter here.
    pub fn apply_writes(&mut self, log: &[(u32, u64)]) {
        for &(addr, v) in log {
            if let Some(off) = addr.checked_sub(GS_PRIV_BASE) {
                if let Some(r) = self.recorder.as_mut() {
                    r.write(addr, v);
                }
                set_priv(&mut self.gs.priv_regs, off, v);
            }
        }
    }

    /// Ends a displayed frame (one VBlank of the original 60 Hz loop).
    pub fn vsync(&mut self, field: u8) {
        if let Some(r) = self.recorder.as_mut() {
            if !r.vsync(field) {
                self.recorder = None;
            }
        }
        self.gs.vsync(field);
        self.vu1_gate.vsync();
        self.stats.vu1_runs = self.vif1.runs;
        self.stats.gs_draws = self.gs.draws_made;
        // The renderer reads this frame's memory where the store cannot
        // stand in (see `Gs::take_mem_wanted`).
        if self.gs.take_mem_wanted() {
            self.gs.flush_frame_pages();
        }
        self.gs.set_lazy_mem(native::lazy_mem());
        if let Some(t) = self.times.as_mut() {
            t.2 += 1;
            if t.2 % 60 == 0 {
                eprintln!(
                    "ps2 time per frame: vu1 {:.2} ms, gs {:.2} ms",
                    t.0 as f64 / 60e6,
                    (t.1 - t.0) as f64 / 60e6
                );
                *t = (0, 0, t.2);
            }
        }
        if let Some(g) = self.gs_prof.as_mut() {
            self.prof_frames += 1;
            if self.prof_frames % 60 == 0 {
                let ms = |x: u64| x as f64 / 1e6 / 60.0;
                eprintln!(
                    "prof gs per frame: p12 kept {:.2}ms owned {:.2}ms | p3 kept {:.2}ms owned {:.2}ms (counts {} {} {} {})",
                    ms(g[0].1), ms(g[1].1), ms(g[2].1), ms(g[3].1), g[0].0 / 60, g[1].0 / 60, g[2].0 / 60, g[3].0 / 60
                );
                *g = [(0, 0); 4];
                if let Some(p) = self.gs.prof.as_mut() {
                    eprintln!(
                        "prof gs parts per frame: settle {:.2}ms image {:.2}ms memwrite {:.2}ms texture {:.2}ms",
                        ms(p[0]), ms(p[1]), ms(p[2]), ms(p[3])
                    );
                    **p = [0; 5];
                }
                if let Some(p) = self.vif1.prof.as_mut() {
                    eprintln!("prof vu1 (60 frames total):\n{}", p.report());
                    **p = Default::default();
                }
                let _ = self.prof_vu1_ns;
            }
        }
    }

    /// Draw commands produced since the last call, for `sor-render`.
    /// VIF1/VU1 and GS state for a snapshot save (see [`state_pack`]).
    pub fn save_state(&self) -> Vec<u8> {
        state_pack(&self.vif1.save_state(), &self.gs.save_state())
    }

    /// Restores [`Frontend::save_state`]'s bytes.
    pub fn load_state(&mut self, data: &[u8]) -> Result<(), String> {
        let (v, g) = state_unpack(data)?;
        let gs = Gs::load_state(g)?;
        self.vif1.load_state(v)?;
        self.gs = gs;
        self.native.forget();
        self.vu1_gate = Default::default();
        Ok(())
    }

    pub fn take_commands(&mut self) -> Vec<Command> {
        self.gs.take_commands()
    }
}

/// Stores a privileged register write. Unknown offsets are ignored (the
/// platform layer keeps every write for reads anyway).
/// One front-end state: the VU1 part, then the GS part, each
/// length-prefixed.
pub fn state_pack(vu1: &[u8], gs: &[u8]) -> Vec<u8> {
    let mut b = Vec::with_capacity(vu1.len() + gs.len() + 8);
    b.extend_from_slice(&(vu1.len() as u32).to_le_bytes());
    b.extend_from_slice(vu1);
    b.extend_from_slice(&(gs.len() as u32).to_le_bytes());
    b.extend_from_slice(gs);
    b
}

/// Splits [`state_pack`]'s bytes.
pub fn state_unpack(b: &[u8]) -> Result<(&[u8], &[u8]), String> {
    let len = |at: usize| -> Result<usize, String> {
        Ok(u32::from_le_bytes(b.get(at..at + 4).ok_or("front-end state truncated")?.try_into().map_err(|_| "state")?) as usize)
    };
    let n = len(0)?;
    let vu1 = b.get(4..4 + n).ok_or("front-end state truncated")?;
    let m = len(4 + n)?;
    let gs = b.get(8 + n..8 + n + m).ok_or("front-end state truncated")?;
    Ok((vu1, gs))
}

pub fn set_priv(r: &mut PrivRegs, off: u32, v: u64) {
    use priv_reg::*;
    match off {
        PMODE => r.pmode = v,
        SMODE1 => r.smode1 = v,
        SMODE2 => r.smode2 = v,
        DISPFB1 => r.dispfb[0] = v,
        DISPLAY1 => r.display[0] = v,
        DISPFB2 => r.dispfb[1] = v,
        DISPLAY2 => r.display[1] = v,
        BGCOLOR => r.bgcolor = v,
        CSR => r.csr = v,
        _ => {}
    }
}

fn channel_name(c: Channel) -> &'static str {
    match c {
        Channel::Vif0 => "vif0",
        Channel::Vif1 => "vif1",
        Channel::Gif => "gif",
        Channel::FromIpu => "fromIPU",
        Channel::ToIpu => "toIPU",
        Channel::Sif0 => "sif0",
        Channel::Sif1 => "sif1",
        Channel::Sif2 => "sif2",
        Channel::FromSpr => "fromSPR",
        Channel::ToSpr => "toSPR",
    }
}

