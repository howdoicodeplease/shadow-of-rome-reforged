//! A running online game: GGRS's requests answered with the fast rewind
//! and the machine.

use std::fmt::Debug;
use std::hash::Hash;
use std::marker::PhantomData;

use ggrs::{GgrsError, GgrsEvent, GgrsRequest, InputStatus, P2PSession, PlayerHandle, SessionState};
use sor_machine::rewind::Rewind;
use sor_machine::{Boot, FrameOut};

use crate::input::{apply, NetInput};

/// GGRS's compile-time settings for this game, by peer address type.
#[derive(Debug)]
pub struct Cfg<A>(PhantomData<A>);

impl<A> ggrs::Config for Cfg<A>
where
    A: Clone + PartialEq + Eq + Hash + Send + Sync + Debug + 'static,
{
    type Input = NetInput;
    type InputPredictor = ggrs::PredictRepeatLast;
    /// The rewind point's key (`Boot::frames`), or `None` for a frame
    /// that could not be kept (played in lockstep).
    type State = Option<u64>;
    type Address = A;
}

/// Frames without a rewind point that are still played ahead (see
/// [`NetGame::step`]).
const LOCKSTEP_AFTER: i32 = 20;

/// What happened over the session (shown in the overlay and logs).
#[derive(Debug, Clone, Copy, Default)]
pub struct NetStats {
    /// Frames played for the first time.
    pub frames: u64,
    /// Times the game went back for a late input.
    pub rollbacks: u64,
    /// Frames played again after going back.
    pub resim: u64,
    /// Most frames played again at once.
    pub max_resim: u32,
    /// Frames this peer waited (time sync, lockstep, too far ahead).
    pub waits: u64,
    /// Frames played in lockstep (no rewind point possible).
    pub lockstep: u64,
    pub desyncs: u64,
}

/// Called before every frame the session runs, after the inputs are in:
/// (machine, every player's input, played again after going back). The
/// host mutes sound for frames played again and carries out commands in
/// the inputs here.
pub type BeforeFrame = Box<dyn FnMut(&mut sor_machine::Machine, &[Option<NetInput>], bool) + Send>;

/// What one call to [`NetGame::step`] did.
#[derive(Default)]
pub struct Step {
    /// Every frame's output, oldest first: the last is the one to show,
    /// the others were played again after going back (or caught up).
    pub outs: Vec<FrameOut>,
    /// Frames run in all (played again ones included).
    pub advanced: u32,
    /// Of those, frames played again after going back.
    pub resim: u32,
    /// Nothing ran: waiting for the other side.
    pub waiting: bool,
}

/// Sessions made in this process (debug dumps: first only).
static SESSIONS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

pub struct NetGame<A>
where
    A: Clone + PartialEq + Eq + Hash + Send + Sync + Debug + 'static,
{
    /// Debug (SOR_NET_HOSTWRITES): page hashes after the last step.
    hashes: Option<Vec<u64>>,
    pub sess: P2PSession<Cfg<A>>,
    pub rw: Rewind,
    pub before_frame: Option<BeforeFrame>,
    /// A peer has gone (timed out or left).
    pub disconnected: bool,
    /// The players whose peer has gone (handles), in the order they went.
    pub gone: Vec<PlayerHandle>,
    /// Players whose connection is shaky right now (no news for a while;
    /// the game waits for them until they come back or time out).
    pub shaky: Vec<PlayerHandle>,
    /// The co-op hook: told which players are away (dropped out, or a
    /// seat kept for someone who left) before every frame, on every PC
    /// alike (the inputs say so).
    pub coop: Option<sor_machine::coop::Handle>,
    /// Host: seats nobody is at, played here with an unplugged pad.
    pub empty: Vec<PlayerHandle>,
    /// Players in the game (the machine's player slots 1..=n).
    players: usize,
    /// Frames to hold back (GGRS's time sync: this side is ahead).
    skip: u32,
    pub stats: NetStats,
    /// Session events in words, oldest first (the host drains it).
    pub log: Vec<String>,
    /// Tests: each frame's RAM checksum as last saved (frame -> sum).
    pub sums: Option<std::collections::BTreeMap<i32, u64>>,
    /// Tests: each frame's [`sor_machine::rewind::deep_hashes`] as last saved.
    pub deep: Option<std::collections::BTreeMap<i32, [u64; 5]>>,
    /// Tests: the inputs each frame was last played with.
    pub used: Option<std::collections::BTreeMap<i32, Vec<Option<NetInput>>>>,
    /// The inputs the recent frames were played with, and which of them
    /// have a rewind point (GGRS frame -> rewind key): going back to a
    /// frame without one starts from the last point before it and plays
    /// the frames between again.
    played: std::collections::BTreeMap<i32, Vec<Option<NetInput>>>,
    kept: std::collections::BTreeMap<i32, u64>,
}

impl<A> NetGame<A>
where
    A: Clone + PartialEq + Eq + Hash + Send + Sync + Debug + 'static,
{
    /// `keep`: rewind points kept (at least the session's prediction
    /// window + 2).
    pub fn new(sess: P2PSession<Cfg<A>>, players: usize, keep: usize) -> Self {
        let keep = keep.max(sess.max_prediction() + 2);
        SESSIONS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        NetGame { sess, rw: Rewind::new(keep), before_frame: None, disconnected: false, gone: Vec::new(), shaky: Vec::new(), coop: None, empty: Vec::new(), players, skip: 0, stats: NetStats::default(), log: Vec::new(), sums: None, deep: None, used: None, played: Default::default(), kept: Default::default(), hashes: None }
    }

    pub fn running(&self) -> bool {
        self.sess.current_state() == SessionState::Running
    }

    fn events(&mut self) {
        let evs: Vec<_> = self.sess.events().collect();
        for e in evs {
            match e {
                GgrsEvent::WaitRecommendation { skip_frames } => self.skip = self.skip.max(skip_frames),
                GgrsEvent::Disconnected { addr } => {
                    self.disconnected = true;
                    let hs = self.sess.handles_by_address(addr.clone());
                    for h in &hs {
                        if !self.gone.contains(h) {
                            self.gone.push(*h);
                        }
                    }
                    self.shaky.retain(|h| !hs.contains(h));
                    self.log.push(format!("{addr:?} left (players {hs:?})"));
                }
                GgrsEvent::NetworkInterrupted { addr, disconnect_timeout } => {
                    for h in self.sess.handles_by_address(addr.clone()) {
                        if !self.shaky.contains(&h) {
                            self.shaky.push(h);
                        }
                    }
                    self.log.push(format!("{addr:?} not heard from (dropped in {disconnect_timeout} ms unless it comes back)"));
                }
                GgrsEvent::NetworkResumed { addr } => {
                    let hs = self.sess.handles_by_address(addr.clone());
                    self.shaky.retain(|h| !hs.contains(h));
                    self.log.push(format!("{addr:?} back"));
                }
                GgrsEvent::DesyncDetected { frame, local_checksum, remote_checksum, addr } => {
                    self.stats.desyncs += 1;
                    self.log.push(format!("desync at frame {frame} with {addr:?}: {local_checksum:x} vs {remote_checksum:x}"));
                }
                GgrsEvent::Synchronizing { addr, total, count } => {
                    if count == 1 || count == total {
                        self.log.push(format!("connecting to {addr:?} ({count}/{total})"));
                    }
                }
                other => self.log.push(format!("{other:?}")),
            }
        }
    }

    /// Puts the game at the start of GGRS frame `frame`, which has no
    /// rewind point of its own (played in lockstep, or a load): from the
    /// last point before it, playing the frames between again with the
    /// inputs they had (all confirmed: they come before the first wrong
    /// guess).
    fn load_before(&mut self, boot: &mut Boot, frame: i32) -> Result<(), String> {
        let kept: Vec<u64> = self.rw.frames().collect();
        let (&from, &key) = self
            .kept
            .range(..frame)
            .rev()
            .find(|(_, k)| kept.contains(k))
            .ok_or_else(|| format!("no rewind point before frame {frame}"))?;
        self.rw.load(boot, key)?;
        self.kept.retain(|f, _| *f <= from);
        for f in from..frame {
            let ins = self.played.get(&f).cloned().ok_or_else(|| format!("inputs of frame {f} are gone"))?;
            self.note_away(&ins);
            if let Some(m) = boot.machine() {
                apply(m, &ins);
                if let Some(cb) = self.before_frame.as_mut() {
                    cb(m, &ins, true);
                }
            }
            boot.frame();
            if f + 1 < frame && self.rw.save(boot).is_ok() {
                self.kept.insert(f + 1, boot.frames);
            }
        }
        self.stats.resim += (frame - from) as u64;
        self.log.push(format!("back to frame {frame} through frame {from}"));
        Ok(())
    }

    /// Tells the co-op hook who is away this frame: a player with no input
    /// (dropped out) or an unplugged one (a kept seat).
    fn note_away(&self, inputs: &[Option<NetInput>]) {
        if let Some(h) = &self.coop {
            let mask = away_mask(inputs);
            h.lock().unwrap_or_else(|e| e.into_inner()).away = mask;
        }
    }

    /// Round trip to player `handle`'s peer, in milliseconds.
    pub fn ping_ms(&self, handle: PlayerHandle) -> Option<u32> {
        self.sess.network_stats(handle).ok().map(|s| s.ping as u32)
    }

    /// One tick: sends this peer's input(s) (`local`: handle and input
    /// per local player) and runs the frames GGRS asks for: usually one,
    /// more after going back, none while waiting.
    pub fn step(&mut self, boot: &mut Boot, local: &[(PlayerHandle, NetInput)]) -> Result<Step, String> {
        // Debug (SOR_NET_HOSTWRITES=1): pages of game memory changed by the
        // PC between steps (not by a frame): anything there is outside the
        // rollback and makes two PCs drift.
        let host_writes = std::env::var_os("SOR_NET_HOSTWRITES").is_some();
        if host_writes {
            if let (Some(m), Some(prev)) = (boot.machine(), self.hashes.as_ref()) {
                let now = crate::delta::page_hashes(&m.ram.main);
                let changed: Vec<String> = now.iter().zip(prev).enumerate().filter(|(_, (a, b))| a != b).map(|(i, _)| format!("{:#x}", i * crate::delta::PAGE)).take(12).collect();
                if !changed.is_empty() {
                    self.log.push(format!("PC wrote game memory between frames (frame {}): pages {}", self.sess.current_frame(), changed.join(" ")));
                }
            }
        }
        let r = self.step_inner(boot, local);
        if host_writes {
            self.hashes = boot.machine().map(|m| crate::delta::page_hashes(&m.ram.main));
        }
        r
    }

    fn step_inner(&mut self, boot: &mut Boot, local: &[(PlayerHandle, NetInput)]) -> Result<Step, String> {
        self.sess.poll_remote_clients();
        self.events();
        let waiting = Step { waiting: true, ..Step::default() };
        if !self.running() {
            return Ok(waiting);
        }
        if self.skip > 0 {
            self.skip -= 1;
            self.stats.waits += 1;
            return Ok(waiting);
        }
        // A frame that cannot be kept is played ahead like any other while
        // a kept frame is close behind it (going back to it starts there
        // and plays the frames between again). Past LOCKSTEP_AFTER frames
        // without one (loads), frames are played only with every input in,
        // so nothing has to go back that far.
        let keepable = boot.rewind_ready().is_ok();
        let cur = self.sess.current_frame();
        let near = self.kept.range(..=cur).next_back().is_some_and(|(f, _)| cur - f < LOCKSTEP_AFTER);
        if !keepable && !near && self.sess.confirmed_frame() < cur {
            self.stats.waits += 1;
            return Ok(waiting);
        }
        for (h, i) in local {
            self.sess.add_local_input(*h, *i).map_err(|e| format!("input: {e}"))?;
        }
        for h in self.empty.clone() {
            self.sess.add_local_input(h, NetInput::away()).map_err(|e| format!("input: {e}"))?;
        }
        let reqs = match self.sess.advance_frame() {
            Ok(r) => r,
            Err(GgrsError::PredictionThreshold) => {
                self.stats.waits += 1;
                return Ok(waiting);
            }
            Err(e) => return Err(format!("advance: {e}")),
        };
        let mut step = Step::default();
        let mut advances_left = reqs.iter().filter(|r| matches!(r, GgrsRequest::AdvanceFrame { .. })).count();
        let mut going_back = false;
        let mut inputs: Vec<Option<NetInput>> = vec![None; self.players];
        let mut at = self.sess.current_frame() - 1;
        let dbg = std::env::var_os("SOR_NET_TRACE").is_some();
        if dbg {
            let names: Vec<String> = reqs.iter().map(|r| match r {
                GgrsRequest::SaveGameState { frame, .. } => format!("S{frame}"),
                GgrsRequest::LoadGameState { frame, .. } => format!("L{frame}"),
                GgrsRequest::AdvanceFrame { .. } => "A".into(),
            }).collect();
            self.log.push(format!("reqs (boot {}): {}", boot.frames, names.join(" ")));
        }
        for r in reqs {
            match r {
                GgrsRequest::SaveGameState { cell, frame } => match {
                    at = frame;
                    // Tests: SOR_NET_FORGET=N keeps no point for every Nth
                    // frame (exercises going back through an earlier one).
                    let forget = std::env::var("SOR_NET_FORGET").ok().and_then(|v| v.parse::<i32>().ok()).is_some_and(|n| n > 0 && frame % n == 0);
                    if forget { Err("forgotten (test)".to_string()) } else { self.rw.save(boot) }
                } {
                    Ok(()) => {
                        // Debug: SOR_NET_DUMP=F1,F2,..: main RAM as saved at
                        // those frames, to net-ram-PID-F.bin (find what
                        // differs between two PCs after a desync).
                        if let Ok(v) = std::env::var("SOR_NET_DUMP") {
                            // Only the first session (later ones overwrite
                            // after a resync).
                            let sess = SESSIONS.load(std::sync::atomic::Ordering::Relaxed);
                            if sess <= 3 && v.split(',').any(|x| x.trim().parse::<i32>().ok() == Some(frame)) {
                                let _ = std::fs::write(format!("net-chains-{}-s{sess}-{frame}.txt", std::process::id()), boot.chains_text());
                                if let Some(m) = boot.machine() {
                                    let _ = std::fs::write(format!("net-ram-{}-s{sess}-{frame}.bin", std::process::id()), &m.ram.main);
                                    {
                                        let pid = std::process::id();
                                        let mut w = sor_platform::Writer::new();
                                        m.plat.save_state(&mut w);
                                        let _ = std::fs::write(format!("net-plat-{pid}-s{sess}-{frame}.bin"), &w.buf);
                                        let mut w = sor_platform::Writer::new();
                                        m.plat.iop.save_state(&mut w);
                                        let _ = std::fs::write(format!("net-iop-{pid}-s{sess}-{frame}.bin"), &w.buf);
                                        let _ = std::fs::write(format!("net-hooks-{pid}-s{sess}-{frame}.bin"), m.hooks.as_ref().map(|x| x.net_save()).unwrap_or_default());
                                        let _ = std::fs::write(format!("net-host-{pid}-s{sess}-{frame}.txt"), format!("{:?}\n{:?}\n{:?}\n{}\n{}\n{:?}\n{}\nspr {:x}\n", m.timers, m.orbit_state, m.cam_ticks, 0, m.crowd_latched, m.lock_out, m.first_person, {
                                            use std::hash::{Hash, Hasher};
                                            let mut h = std::collections::hash_map::DefaultHasher::new();
                                            m.ram.spr.hash(&mut h);
                                            h.finish()
                                        }));
                                    }
                                    // SOR_NET_WHO=ADDR,..: who last wrote each
                                    // (needs SOR_WRITERS=1).
                                    let who: Vec<u32> = std::env::var("SOR_NET_WHO").unwrap_or_default().split(',').filter_map(|x| u32::from_str_radix(x.trim().trim_start_matches("0x"), 16).ok()).collect();
                                    if let Some(w) = m.writers.as_ref() {
                                        let ids: Vec<u8> = w.ram_sites().iter().flat_map(|x| x.to_le_bytes()).collect();
                                        let _ = std::fs::write(format!("net-wr-{}-s{sess}-{frame}.bin", std::process::id()), ids);
                                        let mut st = String::new();
                                        for i in 0..w.count() as u32 {
                                            let names: Vec<String> = w.path(i).iter().filter(|&&f| f != 0).map(|&f| sor_machine::describe(f)).collect();
                                            st += &format!("{i} {}\n", names.join(" < "));
                                        }
                                        let _ = std::fs::write(format!("net-sites-{}-s{sess}-{frame}.txt", std::process::id()), st);
                                        let mut t = String::new();
                                        for a in who {
                                            let path = w.path(w.at(a));
                                            let names: Vec<String> = path.iter().filter(|&&f| f != 0).map(|&f| sor_machine::describe(f)).collect();
                                            t += &format!("{a:08x} dma={} {}\n", w.by_dma(a), names.join(" < "));
                                        }
                                        let _ = std::fs::write(format!("net-who-{}-{frame}.txt", std::process::id()), t);
                                    }
                                }
                            }
                        }
                        self.kept.insert(frame, boot.frames);
                        if let Some(s) = self.sums.as_mut() {
                            s.insert(frame, self.rw.checksum());
                        }
                        if let Some(d) = self.deep.as_mut() {
                            d.insert(frame, sor_machine::rewind::deep_hashes(boot));
                        }
                        cell.save(frame, Some(Some(boot.frames)), Some(self.rw.checksum() as u128))
                    }
                    Err(e) => {
                        self.kept.remove(&frame);
                        if let Some(s) = self.sums.as_mut() {
                            s.remove(&frame);
                        }
                        if std::env::var_os("SOR_NET_DEBUG").is_some() {
                            self.log.push(format!("frame {frame} not kept: {e}"));
                        }
                        self.stats.lockstep += 1;
                        cell.save(frame, Some(None), None);
                    }
                },
                GgrsRequest::LoadGameState { cell, frame } => {
                    at = frame;
                    match cell.load() {
                        Some(Some(key)) => self.rw.load(boot, key)?,
                        _ => self.load_before(boot, frame)?,
                    }
                    self.kept.retain(|f, _| *f <= frame);
                    if std::env::var_os("SOR_NET_DEBUG").is_some() {
                        self.log.push(format!("back to frame {frame} (current {})", self.sess.current_frame()));
                    }
                    self.stats.rollbacks += 1;
                    going_back = true;
                }
                GgrsRequest::AdvanceFrame { inputs: ins } => {
                    for (slot, (i, st)) in inputs.iter_mut().zip(ins) {
                        *slot = (st != InputStatus::Disconnected).then_some(i);
                    }
                    advances_left -= 1;
                    self.note_away(&inputs);
                    if let Some(m) = boot.machine() {
                        apply(m, &inputs);
                        if let Some(cb) = self.before_frame.as_mut() {
                            cb(m, &inputs, going_back && advances_left > 0);
                        }
                    }
                    if let Some(u) = self.used.as_mut() {
                        u.insert(at, inputs.clone());
                    }
                    self.played.insert(at, inputs.clone());
                    at += 1;
                    step.outs.push(boot.frame());
                    step.advanced += 1;
                    if going_back {
                        step.resim += 1;
                    }
                }
            }
        }
        // The last frame run is the new one; the others were replays.
        if going_back && step.resim > 0 {
            step.resim -= 1;
        }
        // Inputs are only needed back to the oldest point still kept.
        let oldest = self.rw.frames().next();
        if let Some(&first) = self.kept.iter().find(|(_, k)| Some(**k) == oldest).map(|(f, _)| f) {
            self.kept.retain(|f, _| *f >= first);
            self.played.retain(|f, _| *f >= first);
        }
        self.stats.frames += (step.advanced - step.resim) as u64;
        self.stats.resim += step.resim as u64;
        self.stats.max_resim = self.stats.max_resim.max(step.resim);
        Ok(step)
    }
}

/// Players 2.. with no input or an unplugged pad (bit per slot).
pub fn away_mask(inputs: &[Option<NetInput>]) -> u8 {
    let mut m = 0;
    for (k, i) in inputs.iter().enumerate().skip(1).take(8) {
        if i.is_none_or(|i| i.flags & crate::input::PRESENT == 0) {
            m |= 1 << k;
        }
    }
    m
}

/// How long a peer may go unheard before it counts as gone.
pub const DISCONNECT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(8);

/// Peers' addresses for [`udp_game`]: (player slot, where its inputs come from).
pub type Peers = Vec<(usize, crate::relay::PeerAddr)>;

/// A session over UDP on `port`: `me` plays slot `me`, the others are at
/// `peers`. `SOR_NET_LAG=delay,jitter,loss` (ms, ms, percent) adds a bad
/// connection on purpose (tests).
pub fn udp_game(port: u16, players: usize, me: usize, hub: bool, peers: &Peers, input_delay: usize, relay: Option<std::sync::Arc<crate::relay::Hub>>) -> Result<NetGame<crate::relay::PeerAddr>, String> {
    use crate::lossy::{Conditions, Lossy};
    use std::time::Duration;
    let sock = ggrs::UdpNonBlockingSocket::bind_to_port(port).map_err(|e| format!("UDP port {port}: {e}"))?;
    let lag: Vec<u64> = std::env::var("SOR_NET_LAG").unwrap_or_default().split(',').filter_map(|v| v.trim().parse().ok()).collect();
    let c = Conditions {
        delay: Duration::from_millis(lag.first().copied().unwrap_or(0)),
        jitter: Duration::from_millis(lag.get(1).copied().unwrap_or(0)),
        loss: lag.get(2).copied().unwrap_or(0) as u32,
    };
    let sock = Lossy::new(sock, c, 0x5eed ^ port as u64);
    let sock = crate::relay::MixSocket { udp: sock, hub: relay };
    let mut b = ggrs::SessionBuilder::<Cfg<crate::relay::PeerAddr>>::new()
        .with_num_players(players)
        .map_err(|e| e.to_string())?
        .with_input_delay(input_delay)
        .with_max_prediction_window(8)
        // A PC that stops for a moment (a level loading, a slow first
        // frame, a busy GPU) is waited for rather than dropped: "not heard
        // from" after 1 s, gone after 8 s.
        .with_disconnect_timeout(DISCONNECT_TIMEOUT)
        .with_disconnect_notify_delay(Duration::from_millis(1000))
        .with_desync_detection_mode(ggrs::DesyncDetection::On { interval: 10 });
    for k in 0..players {
        // The host (`hub`: whoever holds the game's links, player 1 unless
        // the first host left) plays any seat nobody is at (someone who dropped out
        // and may come back) with an unplugged pad (see [`NetGame::away`]).
        let t = match peers.iter().find(|p| p.0 == k) {
            _ if k == me => ggrs::PlayerType::Local,
            Some(p) => ggrs::PlayerType::Remote(p.1),
            None if hub => ggrs::PlayerType::Local,
            None => return Err(format!("no address for player {}", k + 1)),
        };
        b = b.add_player(t, k).map_err(|e| e.to_string())?;
    }
    let sess = b.start_p2p_session(sock).map_err(|e| e.to_string())?;
    let mut g = NetGame::new(sess, players, 12);
    g.empty = (0..players).filter(|&k| k != me && hub && !peers.iter().any(|p| p.0 == k)).collect();
    Ok(g)
}
