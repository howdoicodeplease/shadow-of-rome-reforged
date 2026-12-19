//! Starting an online game, and the reliable channel beside it.
//!
//! The rollback inputs go over UDP (GGRS). Everything that must arrive
//! whole and in order goes over this channel: the join handshake, the
//! game as the host has it at the start (a snapshot, compressed), the
//! session settings, and later chat lines. Framing: a 4-byte length, then
//! the message (bincode).
//!
//! Direct connections use TCP ([`TcpLink`]); other transports (Steam)
//! implement [`Link`] the same way.

use std::io::{ErrorKind, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

/// Bumped whenever the messages or the game's state layout change: both
/// sides must run the same build of the game anyway.
pub const PROTOCOL: u32 = 1;

/// Biggest message accepted (the start snapshot, compressed, fits easily).
const MAX_MSG: usize = 256 << 20;

/// Settings both sides must play with (beyond what the snapshot holds).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SessionConfig {
    /// Players in the game (2..4); the host is player 1.
    pub players: u8,
    /// Frames of input delay (fewer rollbacks, a little lag).
    pub input_delay: u8,
    /// Players' names, by slot.
    pub names: Vec<String>,
    /// Armour colour per slot (RGB), `None` = the game's own.
    pub colours: Vec<Option<[f32; 3]>>,
    /// Game-affecting options, as `key=value` lines (co-op mode, parry
    /// timing, ...): the client sets its own to these while in the game.
    pub options: Vec<(String, String)>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Msg {
    /// Client -> host, first thing.
    Hello { protocol: u32, name: String, udp_port: u16 },
    /// Host -> client: the client's slot (1..3) and the settings.
    Welcome { slot: u8, config: SessionConfig, udp_port: u16 },
    /// Host -> client: refused (full, wrong build, ...).
    Refused { why: String },
    /// Host -> client: the game to start from (a snapshot, deflated).
    Start { snapshot: Vec<u8> },
    /// Client -> host: loaded, ready to play.
    Ready,
    /// Either way: a chat line from player `from` (0..3).
    Chat { from: String, text: String },
    /// Either way: leaving.
    Bye,
}

/// A reliable, ordered message channel to one peer.
pub trait Link: Send {
    fn send(&mut self, m: &Msg) -> Result<(), String>;
    /// The next whole message, if one has arrived (never blocks).
    fn poll(&mut self) -> Result<Option<Msg>, String>;
    /// The peer's address (to tell GGRS where its UDP inputs come from).
    fn peer(&self) -> Option<SocketAddr>;
}

/// [`Link`] over TCP.
pub struct TcpLink {
    s: TcpStream,
    buf: Vec<u8>,
}

impl TcpLink {
    pub fn new(s: TcpStream) -> Result<TcpLink, String> {
        s.set_nodelay(true).map_err(|e| e.to_string())?;
        s.set_nonblocking(true).map_err(|e| e.to_string())?;
        Ok(TcpLink { s, buf: Vec::new() })
    }

    /// Connects to a host (blocking, trying again until `timeout`: the
    /// host may not be listening yet).
    pub fn connect(addr: SocketAddr, timeout: Duration) -> Result<TcpLink, String> {
        let end = Instant::now() + timeout;
        loop {
            match TcpStream::connect_timeout(&addr, Duration::from_secs(3)) {
                Ok(s) => return TcpLink::new(s),
                Err(e) if Instant::now() >= end => return Err(format!("connect to {addr}: {e}")),
                Err(_) => std::thread::sleep(Duration::from_millis(250)),
            }
        }
    }

    /// Waits for the next message, up to `timeout`.
    pub fn wait(&mut self, timeout: Duration) -> Result<Msg, String> {
        let end = Instant::now() + timeout;
        loop {
            if let Some(m) = self.poll()? {
                return Ok(m);
            }
            if Instant::now() > end {
                return Err("the other side stopped answering".into());
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    }
}

impl Link for TcpLink {
    fn send(&mut self, m: &Msg) -> Result<(), String> {
        let body = bincode::serialize(m).map_err(|e| e.to_string())?;
        let mut out = Vec::with_capacity(body.len() + 4);
        out.extend_from_slice(&(body.len() as u32).to_le_bytes());
        out.extend_from_slice(&body);
        // Non-blocking socket: keep at it until all is out.
        let mut sent = 0;
        let end = Instant::now() + Duration::from_secs(300);
        while sent < out.len() {
            match self.s.write(&out[sent..]) {
                Ok(0) => return Err("connection closed".into()),
                Ok(n) => sent += n,
                Err(e) if e.kind() == ErrorKind::WouldBlock => {
                    if Instant::now() > end {
                        return Err("send timed out".into());
                    }
                    std::thread::sleep(Duration::from_millis(1));
                }
                Err(e) => return Err(e.to_string()),
            }
        }
        Ok(())
    }

    fn poll(&mut self) -> Result<Option<Msg>, String> {
        let mut tmp = [0u8; 64 * 1024];
        loop {
            match self.s.read(&mut tmp) {
                Ok(0) => {
                    if self.buf.len() < 4 {
                        return Err("connection closed".into());
                    }
                    break;
                }
                Ok(n) => self.buf.extend_from_slice(&tmp[..n]),
                Err(e) if e.kind() == ErrorKind::WouldBlock => break,
                Err(e) => return Err(e.to_string()),
            }
        }
        if self.buf.len() < 4 {
            return Ok(None);
        }
        let n = u32::from_le_bytes(self.buf[..4].try_into().expect("4 bytes")) as usize;
        if n > MAX_MSG {
            return Err("message too big".into());
        }
        if self.buf.len() < 4 + n {
            return Ok(None);
        }
        let m = bincode::deserialize(&self.buf[4..4 + n]).map_err(|e| format!("bad message: {e}"))?;
        self.buf.drain(..4 + n);
        Ok(Some(m))
    }

    fn peer(&self) -> Option<SocketAddr> {
        self.s.peer_addr().ok()
    }
}

/// Compresses a snapshot for [`Msg::Start`].
pub fn pack(snapshot: &[u8]) -> Vec<u8> {
    let mut e = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::fast());
    e.write_all(snapshot).expect("deflate to memory");
    e.finish().expect("deflate to memory")
}

pub fn unpack(packed: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    flate2::read::DeflateDecoder::new(packed).read_to_end(&mut out).map_err(|e| format!("snapshot: {e}"))?;
    Ok(out)
}

/// Host side: waits for one client on `listener` and runs the handshake.
/// `slot` is the seat it gets; `snapshot` the game to start from.
pub fn host_accept(
    listener: &TcpListener,
    slot: u8,
    config: &SessionConfig,
    udp_port: u16,
    snapshot: &[u8],
    timeout: Duration,
) -> Result<(TcpLink, SocketAddr, String), String> {
    listener.set_nonblocking(true).map_err(|e| e.to_string())?;
    let end = Instant::now() + timeout;
    let (s, _) = loop {
        match listener.accept() {
            Ok(x) => break x,
            Err(e) if e.kind() == ErrorKind::WouldBlock => {
                if Instant::now() > end {
                    return Err("nobody joined".into());
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(e) => return Err(e.to_string()),
        }
    };
    host_handshake(s, slot, config, udp_port, &pack(snapshot))
}

/// Host side, for a client that has connected: hello, welcome, the game
/// (`packed`, see [`pack`]), then waits for it to be loaded. Returns the
/// link, the client's UDP address and its name.
pub fn host_handshake(s: TcpStream, slot: u8, config: &SessionConfig, udp_port: u16, packed: &[u8]) -> Result<(TcpLink, SocketAddr, String), String> {
    let addr = s.peer_addr().map_err(|e| e.to_string())?;
    let mut l = TcpLink::new(s)?;
    let (name, their_udp) = match l.wait(Duration::from_secs(10))? {
        Msg::Hello { protocol, name, udp_port } if protocol == PROTOCOL => (name, udp_port),
        Msg::Hello { protocol, .. } => {
            let _ = l.send(&Msg::Refused { why: format!("different game version (protocol {protocol}, host {PROTOCOL})") });
            return Err("a player with a different game version tried to join".into());
        }
        other => return Err(format!("unexpected {other:?}")),
    };
    l.send(&Msg::Welcome { slot, config: config.clone(), udp_port })?;
    l.send(&Msg::Start { snapshot: packed.to_vec() })?;
    match l.wait(Duration::from_secs(300))? {
        Msg::Ready => {}
        Msg::Bye => return Err(format!("{name} gave up joining")),
        other => return Err(format!("unexpected {other:?}")),
    }
    Ok((l, SocketAddr::new(addr.ip(), their_udp), name))
}

/// Client side: joins the host at `addr` (its reliable port). Returns the
/// link, the slot and settings, the start snapshot and the host's UDP
/// address. Send [`Msg::Ready`] once the snapshot is loaded.
pub fn join(addr: SocketAddr, name: &str, udp_port: u16) -> Result<(TcpLink, u8, SessionConfig, Vec<u8>, SocketAddr), String> {
    let mut l = TcpLink::connect(addr, Duration::from_secs(10))?;
    l.send(&Msg::Hello { protocol: PROTOCOL, name: name.to_string(), udp_port })?;
    let (slot, config, host_udp) = match l.wait(Duration::from_secs(30))? {
        Msg::Welcome { slot, config, udp_port } => (slot, config, udp_port),
        Msg::Refused { why } => return Err(format!("the host said no: {why}")),
        other => return Err(format!("unexpected {other:?}")),
    };
    let snap = match l.wait(Duration::from_secs(300))? {
        Msg::Start { snapshot } => unpack(&snapshot)?,
        other => return Err(format!("unexpected {other:?}")),
    };
    Ok((l, slot, config, snap, SocketAddr::new(addr.ip(), host_udp)))
}
