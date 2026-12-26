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
pub const PROTOCOL: u32 = 13;

/// Biggest message accepted (the start snapshot, compressed, fits easily).
pub const MAX_MSG: usize = 256 << 20;

/// Settings both sides must play with (beyond what the snapshot holds).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SessionConfig {
    /// Players in the game (2..4); a new game's host is player 1.
    pub players: u8,
    /// The host's slot (not 0 once the first host has left).
    pub host: u8,
    /// Frames of input delay (fewer rollbacks, a little lag).
    pub input_delay: u8,
    /// Players' names, by slot.
    pub names: Vec<String>,
    /// Armour colour per slot (RGB), `None` = the game's own.
    pub colours: Vec<Option<[f32; 3]>>,
    /// Game-affecting options, as `key=value` lines (co-op mode, parry
    /// timing, ...): the client sets its own to these while in the game.
    pub options: Vec<(String, String)>,
    /// Armour colour per slot as the game's colour list index.
    pub colour_ids: Vec<u8>,
    /// The mode the host picked in the lobby (the game's own numbering).
    pub mode: u8,
    /// Character per slot (the game's character list index; slot 0 keeps
    /// the level's own).
    pub chars: Vec<u8>,
    /// Starting gear per slot: helmet, shoulder guard, shield (the game's
    /// gear list indices, 0 = none).
    pub gear: Vec<[u8; 3]>,
    /// Team Fights: each slot's side (0 Red, 1 Blue), fighters a side and
    /// the arena.
    pub teams: Vec<u8>,
    pub team_size: u8,
    pub team_place: u8,
}

/// One seat in the lobby.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Seat {
    pub name: String,
    /// Armour colour (the game's colour list index; no two seats share one).
    pub colour: u8,
    /// Character (the game's character list index; 0 = player 1's own).
    pub character: u8,
    /// Starting gear: helmet, shoulder guard, shield (0 = none).
    pub gear: [u8; 3],
    /// Team Fights: the side picked (0 Red, 1 Blue).
    pub team: u8,
    /// Where this player's game inputs come from, as the host saw them
    /// arrive (behind a router: the router's side).
    pub udp: Option<crate::relay::PeerAddr>,
    /// In a running game: this player has dropped out; the seat (and
    /// character) is kept for them, or for anyone who joins next.
    pub away: bool,
}

/// The lobby as the host has it: sent to everyone whenever it changes.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LobbyState {
    /// Four seats; seat 0 is the host.
    pub seats: Vec<Option<Seat>>,
    /// The mode the host has picked (the game's own numbering).
    pub mode: u8,
    /// The host has begun: the game is being made ready.
    pub starting: bool,
    /// Team Fights: fighters a side and the arena (the host's picks).
    pub team_size: u8,
    pub team_place: u8,
}

/// First bytes of the small UDP packets sent in the lobby so routers let
/// the game's traffic through both ways ("hole punching"), then the
/// sender's seat and the seats it has had such packets from (a bit each:
/// the host learns which friends reach each other).
pub const PUNCH: &[u8; 4] = b"SORP";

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
    /// Host -> everyone in the lobby: who sits where, the mode.
    Lobby(LobbyState),
    /// Client -> host: this player's name.
    SetName { name: String },
    /// Client -> host: this player's colour (taken only if nobody has it).
    SetColour { colour: u8 },
    /// Client -> host: this player's character.
    SetCharacter { character: u8 },
    /// Client -> host: this player's starting gear.
    SetGear { gear: [u8; 3] },
    /// Client -> host: this player's side in Team Fights.
    SetTeam { team: u8 },
    /// Host -> client: the game begins. The settings, where every other
    /// player's inputs come from (slot, address) and the game (deflated
    /// [`pack`]). Answer [`Msg::Ready`] once loaded.
    Go { config: SessionConfig, peers: Vec<(u8, crate::relay::PeerAddr)>, snapshot: Vec<u8>, slot: u8 },
    /// Host -> players in a running game: someone is joining (again); stop
    /// playing and wait for the game to come anew ([`Msg::Go`]).
    Regroup { why: String },
    /// Host -> player, just before [`Msg::Go`]: say which memory pages
    /// you hold ([`Msg::Have`]), so only the others are sent.
    Prepare,
    /// Player -> host: the hash of each 4 KB page of this PC's game memory
    /// as it is now ([`crate::delta::page_hashes`]); kept unchanged until
    /// the game arrives.
    Have { hashes: Vec<u64> },
    /// Player -> host: this PC's game and another's drifted apart at
    /// `frame` (the session's checksums differ): hand the game over anew.
    Desync { frame: i32 },
    /// Host -> everyone in a running game: it has gone back to its title.
    /// Stop playing; the lobby is up again, on the same connection.
    /// `seat`: this player's seat there.
    ToLobby { seat: u8 },
    /// Player -> host: nothing arrives from player `seat` any more, while
    /// the host still does: pass their packets on.
    CantReach { seat: u8 },
    /// Host -> player: taken out of the running game (nothing was heard
    /// from them for too long).
    Dropped { why: String },
    /// Either way, now and then: keeps the connection open.
    Alive,
}

/// A reliable, ordered message channel to one peer.
pub trait Link: Send {
    fn send(&mut self, m: &Msg) -> Result<(), String>;
    /// The next whole message, if one has arrived (never blocks).
    fn poll(&mut self) -> Result<Option<Msg>, String>;
    /// The peer's address (to tell GGRS where its UDP inputs come from).
    fn peer(&self) -> Option<crate::relay::PeerAddr>;
}

/// How long a message may be stuck on its way out (the other PC gone
/// without a word) before the connection counts as lost.
const SEND_STALL: Duration = Duration::from_secs(20);

/// How long a player may take to load the game once it is sent. The others
/// wait meanwhile.
const LOAD_TIME: Duration = Duration::from_secs(120);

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
        // Non-blocking socket: keep at it until all is out, as long as
        // something still gets through.
        let mut sent = 0;
        let mut end = Instant::now() + SEND_STALL;
        while sent < out.len() {
            match self.s.write(&out[sent..]) {
                Ok(0) => return Err("connection closed".into()),
                Ok(n) => {
                    sent += n;
                    end = Instant::now() + SEND_STALL;
                }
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
        let mut closed = false;
        loop {
            match self.s.read(&mut tmp) {
                Ok(0) => {
                    closed = true;
                    break;
                }
                Ok(n) => self.buf.extend_from_slice(&tmp[..n]),
                Err(e) if e.kind() == ErrorKind::WouldBlock => break,
                Err(e) => return Err(e.to_string()),
            }
        }
        // Closed: what is left whole is still read, then it is over.
        let whole = self.buf.len() >= 4 && self.buf.len() >= 4 + u32::from_le_bytes(self.buf[..4].try_into().expect("4 bytes")) as usize;
        if closed && !whole {
            return Err("connection closed".into());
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

    fn peer(&self) -> Option<crate::relay::PeerAddr> {
        self.s.peer_addr().ok().map(crate::relay::PeerAddr::Ip)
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

/// Waits on any link for its next message, up to `timeout`.
pub fn wait(l: &mut dyn Link, timeout: Duration) -> Result<Msg, String> {
    let end = Instant::now() + timeout;
    loop {
        if let Some(m) = l.poll()? {
            return Ok(m);
        }
        if Instant::now() > end {
            return Err("the other side stopped answering".into());
        }
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// [`lobby_join`] through a relay: the host is relay id `host`.
pub fn relay_join(hub: std::sync::Arc<crate::relay::Hub>, host: u64, name: &str, udp_port: u16) -> Result<(crate::relay::RelayLink, u8, u16), String> {
    let mut l = crate::relay::RelayLink::new(hub, host);
    l.send(&Msg::Hello { protocol: PROTOCOL, name: name.to_string(), udp_port })?;
    match l.wait(Duration::from_secs(30))? {
        Msg::Welcome { slot, udp_port, .. } => Ok((l, slot, udp_port)),
        Msg::Refused { why } => Err(format!("the host said no: {why}")),
        other => Err(format!("unexpected {other:?}")),
    }
}

/// Client side of the lobby: connects to the host at `addr`, says hello.
/// Returns the link, this player's seat and the host's UDP port.
pub fn lobby_join(addr: SocketAddr, name: &str, udp_port: u16) -> Result<(TcpLink, u8, u16), String> {
    let mut l = TcpLink::connect(addr, Duration::from_secs(10))?;
    l.send(&Msg::Hello { protocol: PROTOCOL, name: name.to_string(), udp_port })?;
    match l.wait(Duration::from_secs(30))? {
        Msg::Welcome { slot, udp_port, .. } => Ok((l, slot, udp_port)),
        Msg::Refused { why } => Err(format!("the host said no: {why}")),
        other => Err(format!("unexpected {other:?}")),
    }
}

/// Host side: sends [`Msg::Go`] to each player and waits until every one
/// has loaded the game. Each entry: (seat, link, the peers it plays with).
/// Returns the links of the players who loaded it, and the seats that
/// dropped out on the way (with why).
pub fn host_go(links: Vec<(u8, Box<dyn Link>, Vec<(u8, crate::relay::PeerAddr)>)>, config: &SessionConfig, game: &[u8], phase: usize, level: i32) -> (Vec<(u8, Box<dyn Link>)>, Vec<(u8, String)>, Vec<String>) {
    let mut asked = Vec::new();
    let mut lost = Vec::new();
    let mut log = Vec::new();
    for (slot, mut l, peers) in links {
        match l.send(&Msg::Prepare) {
            Ok(()) => asked.push((slot, l, peers)),
            Err(e) => lost.push((slot, e)),
        }
    }
    let mut out = Vec::new();
    for (slot, mut l, peers) in asked {
        // What the player holds (an older build that never answers, or a
        // slow one: everything is sent).
        let end = Instant::now() + Duration::from_secs(15);
        let have = loop {
            match l.poll() {
                Ok(Some(Msg::Have { hashes })) => break Ok(hashes),
                Ok(Some(Msg::Bye)) => break Err(format!("player {} gave up loading", slot + 1)),
                Ok(Some(_)) => {}
                Ok(None) if Instant::now() < end => std::thread::sleep(Duration::from_millis(2)),
                Ok(None) => break Ok(Vec::new()),
                Err(e) => break Err(e),
            }
        };
        let have = match have {
            Ok(h) => h,
            Err(e) => {
                lost.push((slot, e));
                continue;
            }
        };
        let t = Instant::now();
        let enc = crate::delta::encode(game, phase, &have, level);
        let (refs, pages) = crate::delta::stats(&enc).unwrap_or_default();
        log.push(format!("player {}: {} KB of {} KB to send ({refs} of {pages} pages already there), packed in {:.2} s", slot + 1, enc.len() / 1024, game.len() / 1024, t.elapsed().as_secs_f64()));
        match l.send(&Msg::Go { config: config.clone(), peers, snapshot: enc, slot }) {
            Ok(()) => out.push((slot, l)),
            Err(e) => lost.push((slot, e)),
        }
    }
    let mut ready = Vec::new();
    for (slot, mut l) in out {
        let r = loop {
            match wait(&mut *l, LOAD_TIME) {
                Ok(Msg::Ready) => break Ok(()),
                Ok(Msg::Bye) => break Err(format!("player {} gave up loading", slot + 1)),
                Ok(_) => {}
                Err(e) => break Err(e),
            }
        };
        match r {
            Ok(()) => ready.push((slot, l)),
            Err(e) => lost.push((slot, e)),
        }
    }
    (ready, lost, log)
}
