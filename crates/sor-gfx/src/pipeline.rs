//! The front end on its own threads, one frame behind the simulation.
//!
//! [`Frontend`](crate::Frontend) runs VIF1/VU1 and the GS on the caller's
//! thread, so a frame costs simulation + VU1 + GS + rendering one after the
//! other. Here VU1 and the GS each get a thread and work on consecutive
//! frames at once: while the caller simulates frame N+2 and draws frame N,
//! VU1 runs frame N+1's packets and the GS assembles frame N+1's draws.
//! Every stage sees exactly the data, in exactly the order, that
//! `Frontend` would give it, so the draws are identical; only when a frame
//! reaches the screen changes (two frames later).
//!
//! Each finished frame comes with a copy of GS local memory as it was at
//! that frame's VSync, which is what a renderer reads alongside the draws
//! (and what textures not yet decoded decode from).

use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use sor_gs::mem::LocalMemory;
use sor_gs::{Command, Gs, PrivRegs};
use sor_platform::hw::{Channel, DmaPacket};
use sor_vu1::{Output, ProgramTable, Vif1};

use crate::{channel_name, record, Stats};

/// One displayed frame, ready to draw.
pub struct Frame {
    /// The draws, as [`Frontend::take_commands`](crate::Frontend::take_commands)
    /// would have returned them.
    pub commands: Vec<Command>,
    /// GS local memory at this frame's VSync.
    pub mem: Box<LocalMemory>,
    pub priv_regs: PrivRegs,
    /// Totals so far (the same counters `Frontend::stats` keeps).
    pub stats: Stats,
    /// Busy time of each stage on this frame.
    pub vu1_time: Duration,
    pub gs_time: Duration,
}

impl Frame {
    /// Hands the memory copy back for reuse (saves a 4 MB allocation a
    /// frame). Optional.
    pub fn recycle(self, p: &Pipeline) {
        let _ = p.spare_tx.try_send(self.mem);
    }
}

enum ToVu1 {
    Frame {
        writes: Vec<(u32, u64)>,
        packets: Vec<DmaPacket>,
        field: u8,
    },
    Widescreen(bool),
    /// Native renderer claims, applied before the next frame (see
    /// `crate::native`).
    Claims {
        claims: Vec<(sor_native::ownership::Owner, Vec<std::ops::Range<u32>>)>,
        retire_before: u64,
    },
    Squeeze(f32),
    Fov(f32),
    /// Snapshot: both stages' state once every earlier frame is through.
    Save(SyncSender<Vec<u8>>),
    /// Snapshot load: replaces both stages' state.
    Load(Vec<u8>, SyncSender<Result<(), String>>),
    /// Bug reports: keep the last frames' input in memory (`Some((frames
    /// a segment, byte limit))`, see [`record::Ring`]) or stop (`None`).
    Ring(Option<(u32, usize)>),
    /// Bug report: the kept frames as a recording, and their count.
    DumpRing(SyncSender<Option<(Vec<u8>, u32)>>),
}

enum GsMsg {
    Frame(ToGs),
    Save(Vec<u8>, SyncSender<Vec<u8>>),
    Load(Vec<u8>, SyncSender<Result<(), String>>),
}

enum Item {
    /// GIF data for a path; `false` feeds it with draws off (owned by a
    /// native item).
    Path(usize, Vec<u8>, bool),
    /// A skimmed program call's GIF data (owned, see `sor_vu1::Output::Skim`).
    Skim(Vec<u8>),
    Writes(Vec<(u32, u64)>),
    /// A native item's place.
    Mark(u64, u32),
}

struct ToGs {
    items: Vec<Item>,
    field: u8,
    stats: Stats,
    vu1_time: Duration,
}

/// The pipelined front end. Dropping it stops its threads.
pub struct Pipeline {
    to_vu1: Option<SyncSender<ToVu1>>,
    frames: Receiver<Frame>,
    spare_tx: SyncSender<Box<LocalMemory>>,
    threads: Vec<JoinHandle<()>>,
    in_flight: usize,
    /// Frames taken off the stage while waiting for a save or load to go
    /// through, handed out before newer ones.
    stash: std::collections::VecDeque<Frame>,
}

/// Frames that may be queued between two stages. With one, each stage
/// works on its own frame and nothing piles up: a slow stage holds the
/// others back instead of letting latency grow.
const DEPTH: usize = 1;

impl Pipeline {
    pub fn new(programs: ProgramTable, widescreen: bool) -> Self {
        let recorder = record::Recorder::from_env(&programs);
        let ring_table = programs.clone();
        let (to_vu1, vu1_rx) = sync_channel::<ToVu1>(DEPTH);
        let (to_gs, gs_rx) = sync_channel::<GsMsg>(DEPTH);
        let (frame_tx, frames) = sync_channel::<Frame>(DEPTH);
        let (spare_tx, spare_rx) = sync_channel::<Box<LocalMemory>>(4);
        let vu1 = std::thread::Builder::new()
            .name("sor-vu1".into())
            .spawn(move || {
                let mut vif1 = Vif1::new(programs);
                vif1.widescreen = widescreen;
                vu1_stage(vif1, recorder, ring_table, vu1_rx, to_gs)
            })
            .expect("spawn VU1 thread");
        let gs = std::thread::Builder::new()
            .name("sor-gs".into())
            .spawn(move || gs_stage(gs_rx, frame_tx, spare_rx))
            .expect("spawn GS thread");
        Pipeline {
            to_vu1: Some(to_vu1),
            frames,
            spare_tx,
            threads: vec![vu1, gs],
            in_flight: 0,
            stash: std::collections::VecDeque::new(),
        }
    }

    /// Queues one simulated frame: its GS register writes, its DMA
    /// transfers in the order they finished, and the field its VSync ends.
    /// Blocks while the VU1 stage still has a frame waiting.
    pub fn submit(&mut self, writes: Vec<(u32, u64)>, packets: Vec<DmaPacket>, field: u8) {
        if let Some(tx) = &self.to_vu1 {
            if tx
                .send(ToVu1::Frame {
                    writes,
                    packets,
                    field,
                })
                .is_ok()
            {
                self.in_flight += 1;
            }
        }
    }

    /// Native renderer: claims for items built since the last frame, and
    /// the oldest frame whose claims are still needed. Send before the
    /// `submit` of the frame whose packets they cover.
    pub fn claim(
        &mut self,
        claims: Vec<(sor_native::ownership::Owner, Vec<std::ops::Range<u32>>)>,
        retire_before: u64,
    ) {
        if let Some(tx) = &self.to_vu1 {
            let _ = tx.send(ToVu1::Claims { claims, retire_before });
        }
    }

    /// Changes the widescreen projection from the next submitted frame on.
    pub fn set_widescreen(&mut self, on: bool) {
        if let Some(tx) = &self.to_vu1 {
            let _ = tx.send(ToVu1::Widescreen(on));
        }
    }

    /// Changes the shape the widescreen picture is shown at (width over
    /// height, see `sor_vu1::squeeze_for`) from the next submitted frame on.
    pub fn set_aspect(&mut self, aspect: f32) {
        if let Some(tx) = &self.to_vu1 {
            let _ = tx.send(ToVu1::Squeeze(sor_vu1::squeeze_for(aspect)));
        }
    }

    /// Changes the field of view (see `sor_vu1::Vif1::fov`) from the next
    /// submitted frame on.
    pub fn set_fov(&mut self, fov: f32) {
        if let Some(tx) = &self.to_vu1 {
            let _ = tx.send(ToVu1::Fov(fov));
        }
    }

    /// Waits for `rx` while the GS stage may still need to hand over
    /// frames (which are kept for [`Pipeline::try_frame`] and co).
    fn await_reply<T>(&mut self, rx: Receiver<T>) -> Option<T> {
        loop {
            match rx.recv_timeout(Duration::from_millis(1)) {
                Ok(v) => return Some(v),
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return None,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                    if let Ok(f) = self.frames.try_recv() {
                        self.stash.push_back(f);
                    }
                }
            }
        }
    }

    /// The VU1 and GS state after every frame submitted so far, for a
    /// snapshot save (`None` if the stages have stopped).
    pub fn save_state(&mut self) -> Option<Vec<u8>> {
        let (tx, rx) = sync_channel(1);
        self.to_vu1.as_ref()?.send(ToVu1::Save(tx)).ok()?;
        self.await_reply(rx)
    }

    /// [`Pipeline::save_state`] without waiting: the state after every
    /// frame submitted so far arrives here once the stages reach it
    /// (another thread may wait for it; frames must still be taken as
    /// usual).
    pub fn save_state_later(&mut self) -> Option<Receiver<Vec<u8>>> {
        let (tx, rx) = sync_channel(1);
        self.to_vu1.as_ref()?.send(ToVu1::Save(tx)).ok()?;
        Some(rx)
    }

    /// Replaces the VU1 and GS state (snapshot load). Frames submitted
    /// before still come out first.
    pub fn load_state(&mut self, data: Vec<u8>) -> Result<(), String> {
        let (tx, rx) = sync_channel(1);
        self.to_vu1
            .as_ref()
            .ok_or("front end stopped")?
            .send(ToVu1::Load(data, tx))
            .map_err(|_| "front end stopped")?;
        self.await_reply(rx).unwrap_or(Err("front end stopped".into()))
    }

    /// Bug reports: keeps the front end's input for the last frames in
    /// memory (about `seconds` at 60 a second, at most `max_bytes`), for
    /// [`Pipeline::dump_ring`]. `seconds == 0` stops and frees it. Reads
    /// only; what is drawn does not change.
    pub fn set_ring(&mut self, seconds: u32, max_bytes: usize) {
        let ring = (seconds > 0).then(|| ((seconds * 60).div_ceil(2), max_bytes));
        if let Some(tx) = self.to_vu1.as_ref() {
            let _ = tx.send(ToVu1::Ring(ring));
        }
    }

    /// The frames [`Pipeline::set_ring`] kept, as a `SORGFX2` recording
    /// (`gfx-replay` plays it), and how many frames it holds.
    pub fn dump_ring(&mut self) -> Option<(Vec<u8>, u32)> {
        let (tx, rx) = sync_channel(1);
        self.to_vu1.as_ref()?.send(ToVu1::DumpRing(tx)).ok()?;
        self.await_reply(rx).flatten()
    }

    /// Frames submitted and not yet returned.
    /// Where a frame's memory copy goes back for reuse when the frame is
    /// consumed on another thread (the render thread): a recycled copy only
    /// takes the pages that changed, a new one costs a zeroed 4 MB
    /// allocation and a full copy every frame.
    pub fn spare_sender(&self) -> SyncSender<Box<LocalMemory>> {
        self.spare_tx.clone()
    }

    pub fn in_flight(&self) -> usize {
        self.in_flight
    }

    /// The oldest finished frame, if there is one.
    pub fn try_frame(&mut self) -> Option<Frame> {
        if let Some(f) = self.stash.pop_front() {
            self.in_flight -= 1;
            return Some(f);
        }
        let f = self.frames.try_recv().ok()?;
        self.in_flight -= 1;
        Some(f)
    }

    /// The oldest frame, waiting for it if it is still in the pipeline
    /// (`None` if nothing is in flight).
    pub fn wait_frame(&mut self) -> Option<Frame> {
        if self.in_flight == 0 {
            return None;
        }
        if let Some(f) = self.stash.pop_front() {
            self.in_flight -= 1;
            return Some(f);
        }
        let f = self.frames.recv().ok()?;
        self.in_flight -= 1;
        Some(f)
    }

    /// Takes frames until at most `keep` are still in flight, oldest first.
    /// A renderer must execute every one of them, in order: GPU frame
    /// buffers carry over from frame to frame (feedback effects, uploads
    /// into buffers), so a frame whose draws are skipped leaves stale or
    /// missing pixels behind. Only the last needs presenting.
    pub fn frames_keeping(&mut self, keep: usize) -> Vec<Frame> {
        let mut out = Vec::new();
        while self.in_flight > keep {
            match self.wait_frame() {
                Some(f) => out.push(f),
                None => break,
            }
        }
        out
    }

    /// Like [`frames_keeping`](Self::frames_keeping), but returns only the
    /// newest frame and drops the rest unrendered. Do not use this to feed a
    /// renderer: skipped draws corrupt its GPU buffers.
    pub fn frame_keeping(&mut self, keep: usize) -> Option<Frame> {
        self.frames_keeping(keep).pop()
    }
}

impl Drop for Pipeline {
    fn drop(&mut self) {
        self.to_vu1 = None;
        // Unblock the GS stage if it is waiting to hand over a frame.
        while self.frames.try_recv().is_ok() {}
        for t in self.threads.drain(..) {
            // Drain while joining so a blocked send never deadlocks.
            while !t.is_finished() {
                while self.frames.try_recv().is_ok() {}
                std::thread::sleep(Duration::from_millis(1));
            }
            let _ = t.join();
        }
    }
}

fn vu1_stage(
    mut vif1: Vif1,
    mut recorder: Option<record::Recorder>,
    ring_table: ProgramTable,
    rx: Receiver<ToVu1>,
    tx: SyncSender<GsMsg>,
) {
    let mut ring: Option<record::Ring> = None;
    let mut ring_cfg: Option<(u32, usize)> = None;
    vif1.free_unpacks_none = sor_native::declared::at_mark();
    let mut gate = crate::native::Vu1Gate::default();
    let mut stats = Stats::default();
    let mut routing = crate::native::NativeRouting::default();
    // PATH2 as sent on, to know an upload's pixels from tags.
    let mut path2 = sor_gs::gif::StreamPos::default();
    while let Ok(msg) = rx.recv() {
        let (writes, packets, field) = match msg {
            ToVu1::Widescreen(on) => {
                vif1.widescreen = on;
                continue;
            }
            ToVu1::Claims { claims, retire_before } => {
                routing.retire_before(retire_before);
                for (o, r) in claims {
                    routing.claim(o, r);
                }
                continue;
            }
            ToVu1::Squeeze(k) => {
                vif1.squeeze = k;
                continue;
            }
            ToVu1::Fov(v) => {
                vif1.fov = v;
                continue;
            }
            ToVu1::Save(reply) => {
                if tx.send(GsMsg::Save(vif1.save_state(), reply)).is_err() {
                    return;
                }
                continue;
            }
            ToVu1::Load(data, reply) => {
                // Frames kept from before the load do not lead into it.
                ring = ring_cfg.map(|(frames, max)| record::Ring::new(&ring_table, frames, max));
                match crate::state_unpack(&data).and_then(|(v, _)| vif1.load_state(v)) {
                    Ok(()) => {
                        // Nor do the claims: the loaded memory holds other
                        // packets at their addresses, whose setup would be
                        // taken for an old item's and left out.
                        routing.forget();
                        gate = Default::default();
                        path2 = Default::default();
                        if tx.send(GsMsg::Load(data, reply)).is_err() {
                            return;
                        }
                    }
                    Err(e) => {
                        let _ = reply.send(Err(e));
                    }
                }
                continue;
            }
            ToVu1::Ring(cfg) => {
                ring_cfg = cfg;
                ring = cfg.map(|(frames, max)| record::Ring::new(&ring_table, frames, max));
                continue;
            }
            ToVu1::DumpRing(reply) => {
                let _ = reply.send(ring.as_mut().and_then(|r| r.dump()));
                continue;
            }
            ToVu1::Frame {
                writes,
                packets,
                field,
            } => (writes, packets, field),
        };
        let t0 = Instant::now();
        if let Some(r) = ring.as_mut() {
            if r.wants_state() {
                // The GS stage answers once every earlier frame is drawn,
                // so the state is the one this frame starts from.
                let (stx, srx) = sync_channel(1);
                if tx.send(GsMsg::Save(vif1.save_state(), stx)).is_err() {
                    return;
                }
                r.begin(srx);
            }
            for &(a, v) in &writes {
                if a >= sor_platform::hw::GS_PRIV_BASE {
                    r.write(a, v);
                }
            }
        }
        let mut items = Vec::with_capacity(packets.len() + 1);
        // Same order as `Frontend`: register writes, then transfers.
        if let Some(r) = recorder.as_mut() {
            for &(a, v) in &writes {
                if a >= sor_platform::hw::GS_PRIV_BASE {
                    r.write(a, v);
                }
            }
        }
        items.push(Item::Writes(writes));
        for p in packets {
            match p.channel {
                Channel::Vif1 => {
                    if let Some(r) = recorder.as_mut() {
                        r.vif1(&p.data);
                    }
                    if let Some(r) = ring.as_mut() {
                        r.vif1(&p.data);
                    }
                    stats.vif1_packets += 1;
                    let r = &routing;
                    let active = r.active(&p);
                    vif1.programs_off = gate.off() && active;
                    vif1.kept_calls_ok = gate.calls_left();
                    let outs = vif1.feed_owned_free(&p.data, &mut |at| r.vif_owned(&p, at), &mut |at| r.vif_free(&p, at));
                    let kept: usize = outs.iter().map(|(at, o)| match o {
                        Output::Path1(g) if !r.vif_owned(&p, *at) => g.len(),
                        _ => 0,
                    }).sum();
                    gate.note(active, kept, std::mem::take(&mut vif1.kept_calls));
                    let mut own: Option<((u64, u32), bool)> = None;
                    // Items left out of the capture whole: their marks
                    // go where they were, before the data that follows.
                    let mut skipped = routing.skipped(&p).into_iter().peekable();
                    for (at, out) in outs {
                        while let Some((_, o)) = skipped.next_if(|s| s.0 <= at) {
                            if routing.place(o) {
                                items.push(Item::Mark(o.frame, o.anchor.0));
                            }
                        }
                        let owned = routing.vif_owner(&p, at);
                        let inside = matches!(&out, Output::Path2(g) if path2.advance(g));
                        if let Some((o, true)) = owned {
                            items.push(Item::Mark(o.frame, o.anchor.0));
                        }
                        // A declared item that carries its own state: its
                        // packets are nothing for the GS (its textures are
                        // resolved at the mark).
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
                            if skip && routing.vif_free(&p, at) {
                                // Its image transfers still reach GS memory.
                                if let Output::Path1(g) | Output::Skim(g) | Output::Path2(g) = &out {
                                    let path = if matches!(out, Output::Path2(_)) { 2 } else { 1 };
                                    if !g.is_empty() {
                                        // The pixels of an upload whose header
                                        // came before go through as they are.
                                        let u = (!inside).then(|| sor_gs::gif::transfers_only(g)).flatten().unwrap_or_else(|| g.clone());
                                        if !u.is_empty() {
                                            items.push(Item::Path(path, u, false));
                                        }
                                    }
                                }
                                continue;
                            }
                        }
                        let draws = owned.is_none();
                        match out {
                            Output::Path1(g) => items.push(Item::Path(1, g, draws)),
                            Output::Skim(g) => items.push(Item::Skim(g)),
                            Output::Path2(g) => items.push(Item::Path(2, g, draws)),
                            Output::Unsupported { hash, .. } => {
                                *stats.unsupported_vu1.entry(hash).or_default() += 1;
                            }
                        }
                    }
                    for (_, o) in skipped {
                        if routing.place(o) {
                            items.push(Item::Mark(o.frame, o.anchor.0));
                        }
                    }
                }
                Channel::Gif => {
                    if let Some(r) = recorder.as_mut() {
                        r.gif(&p.data);
                    }
                    if let Some(r) = ring.as_mut() {
                        r.gif(&p.data);
                    }
                    stats.gif_packets += 1;
                    let routes = routing.route_gif(&p);
                    if let [crate::native::Route::Feed { draws: true, .. }] = routes[..] {
                        items.push(Item::Path(3, p.data, true));
                    } else {
                        for route in routes {
                            match route {
                                crate::native::Route::Mark(o) => items.push(Item::Mark(o.frame, o.anchor.0)),
                                crate::native::Route::Feed { range, draws } => {
                                    items.push(Item::Path(3, p.data[range].to_vec(), draws))
                                }
                            }
                        }
                    }
                }
                other => {
                    *stats.ignored.entry(channel_name(other)).or_default() += 1;
                }
            }
        }
        if let Some(r) = recorder.as_mut() {
            if !r.vsync(field) {
                recorder = None;
            }
        }
        if let Some(r) = ring.as_mut() {
            r.vsync(field);
        }
        gate.vsync();
        let msg = ToGs {
            items,
            field,
            stats: {
                stats.vu1_runs = vif1.runs;
                stats.clone()
            },
            vu1_time: t0.elapsed(),
        };
        if tx.send(GsMsg::Frame(msg)).is_err() {
            return;
        }
    }
}

/// 8 KB pages of GS memory copied for the renderer so far (only pages
/// whose bytes changed since that copy last took them).
pub static MEM_PAGES_COPIED: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn gs_stage(rx: Receiver<GsMsg>, tx: SyncSender<Frame>, spare: Receiver<Box<LocalMemory>>) {
    let mut gs = Gs::new();
    while let Ok(msg) = rx.recv() {
        let msg = match msg {
            GsMsg::Frame(m) => m,
            GsMsg::Save(vu1, reply) => {
                let _ = reply.send(crate::state_pack(&vu1, &gs.save_state()));
                continue;
            }
            GsMsg::Load(data, reply) => {
                let r = crate::state_unpack(&data).and_then(|(_, g)| Gs::load_state(g)).map(|g| gs = g);
                let _ = reply.send(r);
                continue;
            }
        };
        let t0 = Instant::now();
        gs.set_lazy_mem(crate::native::lazy_mem());
        for item in msg.items {
            match item {
                Item::Path(p, data, true) => gs.feed_path(p, &data),
                // A skipped owned call (`Vif1::feed_owned_free`).
                Item::Path(2, data, false) if data.is_empty() => gs.virtual_kick(),
                Item::Path(p, data, false) => {
                    gs.draws_enabled = false;
                    gs.feed_path(p, &data);
                    gs.draws_enabled = true;
                }
                Item::Skim(data) => {
                    gs.draws_enabled = false;
                    gs.skim = true;
                    gs.feed_path(1, &data);
                    gs.skim = false;
                    gs.draws_enabled = true;
                }
                Item::Mark(frame, anchor) => {
                    gs.mark_native(frame, anchor);
                    if let Some(t) = sor_native::declared::at_mark_textures(frame, anchor) {
                        gs.resolve_declared(&t.tex0s, t.own_sampler, t.env_tex, &t.regs, t.regs_before);
                    }
                }
                Item::Writes(w) => {
                    for (addr, v) in w {
                        if let Some(off) = addr.checked_sub(sor_platform::hw::GS_PRIV_BASE) {
                            crate::set_priv(&mut gs.priv_regs, off, v);
                        }
                    }
                }
            }
        }
        gs.vsync(msg.field);
        let commands = gs.take_commands();
        // Textures these draws hold now decode from the copy below.
        gs.detach_textures();
        let mut mem = spare.try_recv().unwrap_or_default();
        if gs.take_mem_wanted() {
            gs.flush_frame_pages();
        }
        // Only the page generations when the bytes are unchanged (uploads
        // go to the texture store; see `Gs::lazy_mem`).
        let pages = mem.sync_from(&gs.mem);
        MEM_PAGES_COPIED.fetch_add(pages as u64, std::sync::atomic::Ordering::Relaxed);
        let frame = Frame {
            commands,
            mem,
            priv_regs: gs.priv_regs,
            stats: Stats { gs_draws: gs.draws_made, ..msg.stats },
            vu1_time: msg.vu1_time,
            gs_time: t0.elapsed(),
        };
        if tx.send(frame).is_err() {
            return;
        }
    }
}
