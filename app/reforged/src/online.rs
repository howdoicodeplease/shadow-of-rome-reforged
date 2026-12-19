//! Online co-op (F1 > Controller > Online co-op): one PC hosts its game,
//! a friend joins it as player 2 from another PC.
//!
//! Both PCs run the whole game. `sor-net` does the rollback netcode (each
//! side plays on with a guess of the other's buttons and goes back a few
//! frames when the real ones differ); this file is the game's side:
//!
//! * hosting: a port is opened; when a friend connects, the host's game
//!   is paused, saved (with the mods' state, `Boot::net_snapshot`) and
//!   sent; play starts once the friend has loaded it;
//! * joining: the friend's own game is kept aside (put back when they
//!   leave), the host's is loaded, and nothing is written to the friend's
//!   save folder while in it;
//! * the settings that change how the game plays ([`NetSettings`]) are
//!   the host's on both PCs for the whole session;
//! * chat lines go over the same connection as the game hand-over.
//!
//! What still only works offline (the PC load browser, the travel pop-up,
//! the difficulty overlay, the co-op title screen, mouse clicks in the
//! game's menus) is switched to the game's own screens while online, on
//! both PCs alike, because anything one PC alone does to the game would
//! make the two games drift apart.

use std::net::{SocketAddr, TcpListener, ToSocketAddrs};
use std::sync::mpsc::{channel, Receiver};
use std::time::Instant;

use sor_net::lobby::{self, Link, Msg, SessionConfig, TcpLink};
use sor_net::{NetGame, NetInput};
use sor_platform::{Reader, Writer};

/// The port hosts listen on unless controls.ini says otherwise (TCP for
/// the hand-over and chat, UDP for the game).
pub const DEFAULT_PORT: u16 = 7777;
/// Frames of input delay (each side's presses take effect this many
/// frames later, so fewer guesses go wrong).
pub const INPUT_DELAY: usize = 2;

/// Settings that change how the game plays. The host's are used on both
/// PCs while a session runs (sent with the game).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct NetSettings {
    pub instant_fades: bool,
    pub blood_pools: u32,
    pub fast_decompress: bool,
    /// 0 play, 1 skip, 2 skip keeping cutscenes (display.ini rows).
    pub octavian: u8,
    pub octavian_cutscenes: bool,
    pub octavian_recap: bool,
    pub octavian_coins: bool,
    pub title_modern: bool,
    pub draw_distance: u32,
    pub circle_back: bool,
    pub shake: u32,
    pub sub_size: u8,
    pub sub_back: u8,
    /// Culling cone (wide, tall) of the host's picture shape.
    pub cull: (f32, f32),
    /// The game's "do not switch off" save boxes shown.
    pub card_messages: bool,
}

impl NetSettings {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = Writer::new();
        w.u8(1);
        w.bool(self.instant_fades);
        w.u32(self.blood_pools);
        w.bool(self.fast_decompress);
        w.u8(self.octavian);
        w.bool(self.octavian_cutscenes);
        w.bool(self.octavian_recap);
        w.bool(self.octavian_coins);
        w.bool(self.title_modern);
        w.u32(self.draw_distance);
        w.bool(self.circle_back);
        w.u32(self.shake);
        w.u8(self.sub_size);
        w.u8(self.sub_back);
        w.u32(self.cull.0.to_bits());
        w.u32(self.cull.1.to_bits());
        w.bool(self.card_messages);
        w.buf
    }

    pub fn decode(b: &[u8]) -> Result<NetSettings, String> {
        let e = |e: sor_platform::SnapError| format!("settings: {e:?}");
        let mut r = Reader::new(b);
        if r.u8().map_err(e)? != 1 {
            return Err("settings from a different version".into());
        }
        Ok(NetSettings {
            instant_fades: r.bool().map_err(e)?,
            blood_pools: r.u32().map_err(e)?,
            fast_decompress: r.bool().map_err(e)?,
            octavian: r.u8().map_err(e)?,
            octavian_cutscenes: r.bool().map_err(e)?,
            octavian_recap: r.bool().map_err(e)?,
            octavian_coins: r.bool().map_err(e)?,
            title_modern: r.bool().map_err(e)?,
            draw_distance: r.u32().map_err(e)?,
            circle_back: r.bool().map_err(e)?,
            shake: r.u32().map_err(e)?,
            sub_size: r.u8().map_err(e)?,
            sub_back: r.u8().map_err(e)?,
            cull: (f32::from_bits(r.u32().map_err(e)?), f32::from_bits(r.u32().map_err(e)?)),
            card_messages: r.bool().map_err(e)?,
        })
    }
}

/// What a host sends a friend: the game, its graphics state and the
/// settings.
pub fn pack_start(game: &[u8], fe: &[u8], settings: &NetSettings) -> Vec<u8> {
    let mut w = Writer::new();
    w.buf.extend_from_slice(b"SORONL01");
    w.bytes(game);
    w.bytes(fe);
    w.bytes(&settings.encode());
    w.buf
}

/// The parts of [`pack_start`]'s bytes.
pub fn unpack_start(b: &[u8]) -> Result<(Vec<u8>, Vec<u8>, NetSettings), String> {
    if b.len() < 8 || &b[..8] != b"SORONL01" {
        return Err("not a game from this version".into());
    }
    let e = |e: sor_platform::SnapError| format!("game: {e:?}");
    let mut r = Reader::new(&b[8..]);
    let game = r.bytes().map_err(e)?;
    let fe = r.bytes().map_err(e)?;
    let s = NetSettings::decode(&r.bytes().map_err(e)?)?;
    Ok((game, fe, s))
}

/// A friend who joined: link, their UDP address, their name.
type Handed = Result<(TcpLink, SocketAddr, String), String>;
/// What joining brings back: link, slot, session settings, the game, the
/// host's UDP address.
type Joined = Result<(TcpLink, u8, SessionConfig, Vec<u8>, SocketAddr), String>;

pub enum Phase {
    /// Host: waiting for a friend to connect.
    Waiting(TcpListener),
    /// Host: a friend connected; the game is paused until it is handed
    /// over. The snapshot is taken on the game thread (`stream` waits).
    Connected(std::net::TcpStream),
    /// Host: the game is on its way (thread).
    Sending(Receiver<Handed>),
    /// Friend: joining (thread).
    Joining(Receiver<Joined>),
    /// Friend: the host's game arrived; loaded on the game thread.
    Arrived(Box<(TcpLink, u8, SessionConfig, Vec<u8>, SocketAddr)>),
    Playing,
}

pub struct Online {
    pub host: bool,
    pub phase: Phase,
    pub port: u16,
    pub name: String,
    pub net: Option<NetGame<SocketAddr>>,
    pub link: Option<TcpLink>,
    /// This PC's player slot (0 = player 1, the host).
    pub me: usize,
    pub players: u8,
    /// The other player's name.
    pub peer: String,
    /// Friend: the host's settings, in force while the session runs.
    pub settings: Option<NetSettings>,
    /// Lines to show (joins, leaves, chat).
    pub notes: Vec<String>,
    /// Chat: the line being typed (None = not typing).
    pub typing: Option<String>,
    /// The last chat lines (name, text), newest last.
    pub chat: Vec<(String, String, Instant)>,
    /// Set when the session has ended (left, lost, refused): the game
    /// tidies up and drops this.
    pub ended: Option<String>,
    started: Instant,
}

impl Online {
    /// Starts hosting on `port`.
    pub fn host(port: u16, name: &str) -> Result<Online, String> {
        let l = TcpListener::bind(("0.0.0.0", port)).map_err(|e| format!("cannot open port {port}: {e}"))?;
        l.set_nonblocking(true).map_err(|e| e.to_string())?;
        Ok(Online::new(true, Phase::Waiting(l), port, name))
    }

    /// Starts joining the host at `address` ("1.2.3.4:7777", a name, or
    /// an address without a port for the default one).
    pub fn join(address: &str, port: u16, name: &str) -> Result<Online, String> {
        let a = address.trim();
        if a.is_empty() {
            return Err("type the host's address first".into());
        }
        let with_port = if a.contains(':') { a.to_string() } else { format!("{a}:{DEFAULT_PORT}") };
        let addr = with_port
            .to_socket_addrs()
            .map_err(|e| format!("{a}: {e}"))?
            .find(SocketAddr::is_ipv4)
            .ok_or_else(|| format!("{a}: no address"))?;
        let (tx, rx) = channel();
        let n = name.to_string();
        // This PC's UDP port: the host's game port if free, else any.
        let udp = free_udp(port);
        std::thread::Builder::new()
            .name("online-join".into())
            .spawn(move || {
                let _ = tx.send(lobby::join(addr, &n, udp));
            })
            .map_err(|e| e.to_string())?;
        let mut o = Online::new(false, Phase::Joining(rx), udp, name);
        o.notes.push(format!("Joining {addr}..."));
        Ok(o)
    }

    fn new(host: bool, phase: Phase, port: u16, name: &str) -> Online {
        Online {
            host,
            phase,
            port,
            name: name.to_string(),
            net: None,
            link: None,
            me: if host { 0 } else { 1 },
            players: 2,
            peer: String::new(),
            settings: None,
            notes: Vec::new(),
            typing: None,
            chat: Vec::new(),
            ended: None,
            started: Instant::now(),
        }
    }

    /// The game runs (no hand-over going on).
    pub fn playing(&self) -> bool {
        matches!(self.phase, Phase::Playing)
    }

    /// The game must wait (a friend is being handed the game, or this PC
    /// is joining). A friend who has just connected does not stop it: the
    /// game runs on until a frame where it can be saved.
    pub fn holds_game(&self) -> bool {
        matches!(self.phase, Phase::Sending(_) | Phase::Joining(_) | Phase::Arrived(_))
    }

    /// Host, once a tick while waiting: a friend connecting.
    pub fn poll_accept(&mut self) {
        let Phase::Waiting(l) = &self.phase else { return };
        match l.accept() {
            Ok((s, a)) => {
                let _ = s.set_nonblocking(false);
                self.notes.push(format!("A friend is connecting from {}...", a.ip()));
                self.phase = Phase::Connected(s);
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
            Err(e) => self.ended = Some(format!("Hosting stopped: {e}")),
        }
    }

    /// Host: the game to hand over is ready (`start` from [`pack_start`]).
    pub fn send_game(&mut self, start: Vec<u8>) {
        let Phase::Connected(s) = std::mem::replace(&mut self.phase, Phase::Playing) else { return };
        let (tx, rx) = channel();
        let port = self.port;
        let cfg = SessionConfig { players: self.players, input_delay: INPUT_DELAY as u8, names: vec![self.name.clone()], ..Default::default() };
        let spawned = std::thread::Builder::new().name("online-send".into()).spawn(move || {
            let packed = lobby::pack(&start);
            let _ = tx.send(lobby::host_handshake(s, 1, &cfg, port, &packed));
        });
        match spawned {
            Ok(_) => self.phase = Phase::Sending(rx),
            Err(e) => self.ended = Some(e.to_string()),
        }
    }

    /// Host: the hand-over finished? Starts the session when it has.
    pub fn poll_sent(&mut self) {
        let Phase::Sending(rx) = &self.phase else { return };
        let Ok(r) = rx.try_recv() else { return };
        match r.and_then(|(link, udp, name)| {
            let g = sor_net::session::udp_game(self.port, self.players as usize, 0, &vec![(1, udp)], INPUT_DELAY)?;
            Ok((link, g, name))
        }) {
            Ok((link, g, name)) => {
                self.notes.push(format!("{name} joined as player 2"));
                self.peer = name;
                self.link = Some(link);
                self.net = Some(g);
                self.phase = Phase::Playing;
                self.started = Instant::now();
            }
            Err(e) => {
                // Back to waiting for someone else.
                self.notes.push(format!("Joining failed: {e}"));
                match TcpListener::bind(("0.0.0.0", self.port)) {
                    Ok(l) => {
                        let _ = l.set_nonblocking(true);
                        self.phase = Phase::Waiting(l);
                    }
                    Err(e) => self.ended = Some(format!("Hosting stopped: {e}")),
                }
            }
        }
    }

    /// Friend: has the host's game arrived?
    pub fn poll_joined(&mut self) {
        let Phase::Joining(rx) = &self.phase else { return };
        let Ok(r) = rx.try_recv() else { return };
        match r {
            Ok(x) => self.phase = Phase::Arrived(Box::new(x)),
            Err(e) => self.ended = Some(format!("Could not join: {e}")),
        }
    }

    /// Friend: the game has been loaded; tells the host and starts the
    /// session.
    pub fn joined(&mut self, link: TcpLink, slot: u8, host_udp: SocketAddr, host_name: String) -> Result<(), String> {
        let mut link = link;
        self.me = slot as usize;
        let g = sor_net::session::udp_game(self.port, self.players as usize, self.me, &vec![(0, host_udp)], INPUT_DELAY)?;
        link.send(&Msg::Ready)?;
        self.notes.push(format!("Joined {host_name}'s game as player {}", self.me + 1));
        self.peer = host_name;
        self.link = Some(link);
        self.net = Some(g);
        self.phase = Phase::Playing;
        self.started = Instant::now();
        Ok(())
    }

    /// Chat and the link's end, once a tick.
    pub fn poll_link(&mut self) {
        let Some(l) = self.link.as_mut() else { return };
        loop {
            match l.poll() {
                Ok(Some(Msg::Chat { from, text })) => {
                    self.chat.push((from, text, Instant::now()));
                    if self.chat.len() > 8 {
                        self.chat.remove(0);
                    }
                }
                Ok(Some(Msg::Bye)) => {
                    self.ended = Some(format!("{} left the game", self.peer));
                    break;
                }
                Ok(Some(_)) => {}
                Ok(None) => break,
                Err(_) => {
                    self.ended = Some(format!("Lost the connection to {}", if self.peer.is_empty() { "the other player" } else { &self.peer }));
                    break;
                }
            }
        }
        if self.net.as_ref().is_some_and(|n| n.disconnected) && self.ended.is_none() {
            self.ended = Some(format!("{} is no longer connected", self.peer));
        }
    }

    /// Sends a chat line (also shown here).
    pub fn say(&mut self, text: &str) {
        let text: String = text.trim().chars().take(120).collect();
        if text.is_empty() {
            return;
        }
        if let Some(l) = self.link.as_mut() {
            let _ = l.send(&Msg::Chat { from: self.name.clone(), text: text.clone() });
        }
        self.chat.push((self.name.clone(), text, Instant::now()));
        if self.chat.len() > 8 {
            self.chat.remove(0);
        }
    }

    /// Leaves (tells the other side).
    pub fn leave(&mut self) {
        if let Some(l) = self.link.as_mut() {
            let _ = l.send(&Msg::Bye);
        }
        self.link = None;
        self.net = None;
        self.ended.get_or_insert_with(|| "Left the online game".into());
    }

    /// One line for the overlay: who, ping, rollbacks.
    pub fn status(&self) -> String {
        match &self.phase {
            Phase::Waiting(_) => format!("Hosting on port {}: waiting for a friend", self.port),
            Phase::Connected(_) | Phase::Sending(_) => "A friend is joining: sending the game...".into(),
            Phase::Joining(_) | Phase::Arrived(_) => "Joining...".into(),
            Phase::Playing => {
                let other = if self.host { 1 } else { 0 };
                let ping = self.net.as_ref().and_then(|n| n.ping_ms(other)).map_or("?".into(), |p| format!("{p} ms"));
                let rb = self.net.as_ref().map_or(0, |n| n.stats.rollbacks);
                format!("Online with {}: ping {ping}, {rb} rollbacks", self.peer)
            }
        }
    }

    /// One tick of play: sends this PC's input, runs the frames the
    /// session asks for. `None` while waiting for the other side.
    pub fn step(&mut self, boot: &mut sor_machine::Boot, input: NetInput) -> Option<Vec<sor_machine::FrameOut>> {
        let me = self.me;
        let net = self.net.as_mut()?;
        match net.step(boot, &[(me, input)]) {
            Ok(s) if s.outs.is_empty() => None,
            Ok(s) => Some(s.outs),
            Err(e) => {
                self.ended = Some(format!("Online game stopped: {e}"));
                None
            }
        }
    }

    /// Log lines from the session (desyncs, connects).
    pub fn take_log(&mut self) -> Vec<String> {
        self.net.as_mut().map(|n| std::mem::take(&mut n.log)).unwrap_or_default()
    }
}

/// `port` if it is free for UDP, else one the system picks.
fn free_udp(port: u16) -> u16 {
    if std::net::UdpSocket::bind(("0.0.0.0", port)).is_ok() {
        return port;
    }
    std::net::UdpSocket::bind(("0.0.0.0", 0)).and_then(|s| s.local_addr()).map_or(port, |a| a.port())
}

/// This PC's address on the home network (shown to the host, for a
/// friend in the same house). The internet address is the router's.
pub fn local_ip() -> Option<std::net::IpAddr> {
    let s = std::net::UdpSocket::bind(("0.0.0.0", 0)).ok()?;
    s.connect(("192.0.2.1", 9)).ok()?;
    s.local_addr().ok().map(|a| a.ip())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_round_trip() {
        let s = NetSettings { instant_fades: true, blood_pools: 300, octavian: 2, cull: (1.5, 1.0), sub_size: 2, ..Default::default() };
        assert_eq!(NetSettings::decode(&s.encode()).unwrap(), s);
        let p = pack_start(b"game", b"fe", &s);
        let (g, f, t) = unpack_start(&p).unwrap();
        assert_eq!((g.as_slice(), f.as_slice(), t), (&b"game"[..], &b"fe"[..], s));
    }
}
