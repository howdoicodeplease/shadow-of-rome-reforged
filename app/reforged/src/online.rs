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

use std::net::{SocketAddr, TcpListener, ToSocketAddrs, UdpSocket};
use std::sync::mpsc::{channel, Receiver};
use std::time::Instant;

use sor_net::lobby::{self, Link, LobbyState, Msg, Seat, SessionConfig, TcpLink};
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

/// What joining brings back: link, seat, the host's UDP port.
type Joined = Result<(TcpLink, u8, u16), String>;

/// Players in an online game at most.
pub const SEATS: usize = 4;
/// Longest name shown.
pub const NAME_MAX: usize = 16;

pub enum Phase {
    /// Friend: connecting to the host (thread).
    Connecting(Receiver<Joined>),
    /// Everyone: in the lobby (host: taking players in).
    Lobby,
    /// Host: began; the game is being made ready (a new game runs on the
    /// host alone until it can be saved and sent).
    Starting,
    /// Host: the game is on its way to everyone (thread).
    Sending(Receiver<(Vec<(u8, TcpLink)>, Vec<(u8, String)>)>),
    /// Friend: the host's game arrived (settings, peers, game, this PC's
    /// seat); loaded on the game thread.
    Arrived(Box<(SessionConfig, Vec<(u8, SocketAddr)>, Vec<u8>, u8)>),
    Playing,
    /// Friend, in a running game: someone is joining (again); the game
    /// waits until the host sends it anew.
    Regroup,
}

/// How long the game may go without reaching a player over UDP after it
/// began before that is given up on.
const UDP_SYNC_SECS: u64 = 30;

/// Host: a connection that has not said hello yet.
struct Pending {
    link: TcpLink,
    since: Instant,
}

pub struct Online {
    pub host: bool,
    pub phase: Phase,
    /// This PC's UDP port for the game (host: also its TCP port).
    pub port: u16,
    pub name: String,
    pub net: Option<NetGame<SocketAddr>>,
    /// Host: everyone's link by seat. Friend: the host's (seat 0).
    pub links: Vec<(u8, TcpLink)>,
    listener: Option<TcpListener>,
    pending: Vec<Pending>,
    /// The lobby: seats, mode (the host's copy is the real one).
    pub lobby: LobbyState,
    /// Host: the lobby changed since it was last sent.
    dirty: bool,
    /// The lobby's UDP socket (on the game port) and when it last punched.
    udp: Option<UdpSocket>,
    punched: Option<Instant>,
    /// Friend: the host's address (TCP) and UDP port.
    host_addr: Option<SocketAddr>,
    host_udp: u16,
    /// This PC's player slot (0 = player 1, the host).
    pub me: usize,
    pub players: u8,
    /// Friend: the host's settings, in force while the session runs.
    pub settings: Option<NetSettings>,
    /// The session's settings as the game began (names, colours, mode).
    pub config: Option<SessionConfig>,
    /// Lines to show (joins, leaves, chat).
    pub notes: Vec<String>,
    /// Chat: the line being typed (None = not typing).
    pub typing: Option<String>,
    /// The last chat lines (name, text), newest last.
    pub chat: Vec<(String, String, Instant)>,
    /// Set when the session has ended (left, lost, refused): the game
    /// tidies up and drops this.
    pub ended: Option<String>,
    /// Host: the game is being handed over again in a running session
    /// (someone came back, or dropped out while it was being sent).
    pub regroup: bool,
    /// When the current session began (for the UDP reach time-out).
    began: Option<Instant>,
    /// Players already reported as dropped out / not heard from.
    told_gone: Vec<usize>,
    told_shaky: Vec<usize>,
}

fn seats_empty() -> Vec<Option<Seat>> {
    vec![None; SEATS]
}

/// The first colour (from 1, after the game's own) no seat has.
pub fn free_colour(seats: &[Option<Seat>], count: u8) -> u8 {
    (1..count).chain(std::iter::once(0)).find(|c| !seats.iter().flatten().any(|s| s.colour == *c)).unwrap_or(0)
}

/// The next colour from `from` in direction `dir` (+1 / -1) that no other
/// seat than `me` has; `from` itself if none is free.
pub fn next_colour(seats: &[Option<Seat>], me: usize, from: u8, dir: i32, count: u8) -> u8 {
    let n = count as i32;
    let mut c = from as i32;
    for _ in 0..n {
        c = (c + dir).rem_euclid(n);
        let taken = seats.iter().enumerate().any(|(k, s)| k != me && s.as_ref().is_some_and(|s| s.colour as i32 == c));
        if !taken {
            return c as u8;
        }
    }
    from
}

/// A name as kept: trimmed, at most [`NAME_MAX`] characters, never empty.
pub fn clean_name(n: &str) -> String {
    let t: String = n.trim().chars().filter(|c| !c.is_control()).take(NAME_MAX).collect();
    if t.is_empty() {
        "Player".into()
    } else {
        t
    }
}

impl Online {
    /// Starts hosting on `port` (TCP for the lobby, UDP for the game).
    /// `colours`: how many armour colours there are.
    pub fn host(port: u16, name: &str, colours: u8) -> Result<Online, String> {
        let l = TcpListener::bind(("0.0.0.0", port)).map_err(|e| format!("cannot open port {port}: {e}"))?;
        l.set_nonblocking(true).map_err(|e| e.to_string())?;
        let mut o = Online::new(true, Phase::Lobby, port, name);
        o.listener = Some(l);
        o.udp = lobby_udp(port);
        let mut seats = seats_empty();
        seats[0] = Some(Seat { name: o.name.clone(), colour: free_colour(&seats, colours), character: 0, gear: [0; 3], away: false, udp: None });
        o.lobby = LobbyState { seats, mode: 0, starting: false };
        Ok(o)
    }

    /// Starts joining the host at `address` ("1.2.3.4:7777", a name, or
    /// an address without a port for the default one).
    pub fn join(address: &str, port: u16, name: &str) -> Result<Online, String> {
        let a = address.trim();
        if a.is_empty() {
            return Err("type the host's address first".into());
        }
        let with_port = if a.contains(':') { a.to_string() } else { format!("{a}:{port}") };
        let addr = with_port
            .to_socket_addrs()
            .map_err(|e| format!("{a}: {e}"))?
            .find(SocketAddr::is_ipv4)
            .ok_or_else(|| format!("{a}: no address"))?;
        let (tx, rx) = channel();
        let n = clean_name(name);
        // This PC's UDP port: the host's game port if free, else any.
        let udp = free_udp(port);
        std::thread::Builder::new()
            .name("online-join".into())
            .spawn(move || {
                let _ = tx.send(lobby::lobby_join(addr, &n, udp));
            })
            .map_err(|e| e.to_string())?;
        let mut o = Online::new(false, Phase::Connecting(rx), udp, name);
        o.host_addr = Some(addr);
        o.notes.push(format!("Joining {addr}..."));
        Ok(o)
    }

    fn new(host: bool, phase: Phase, port: u16, name: &str) -> Online {
        Online {
            host,
            phase,
            port,
            name: clean_name(name),
            net: None,
            links: Vec::new(),
            listener: None,
            pending: Vec::new(),
            lobby: LobbyState { seats: seats_empty(), mode: 0, starting: false },
            dirty: true,
            udp: None,
            punched: None,
            host_addr: None,
            host_udp: port,
            me: if host { 0 } else { 1 },
            players: 1,
            settings: None,
            config: None,
            notes: Vec::new(),
            typing: None,
            chat: Vec::new(),
            ended: None,
            regroup: false,
            began: None,
            told_gone: Vec::new(),
            told_shaky: Vec::new(),
        }
    }

    /// The game runs (no hand-over going on).
    pub fn playing(&self) -> bool {
        matches!(self.phase, Phase::Playing)
    }

    /// The lobby screen is up (connecting, choosing, starting, loading).
    /// Not while a running game is handed over again (a note says so).
    pub fn in_lobby(&self) -> bool {
        !self.playing() && !self.regroup && !matches!(self.phase, Phase::Regroup) && !(self.config.is_some() && matches!(self.phase, Phase::Arrived(_)))
    }

    /// A seat's name (by player number).
    fn seat_name(&self, k: usize) -> String {
        self.lobby.seats.get(k).and_then(|s| s.as_ref()).map(|s| s.name.clone()).unwrap_or_else(|| format!("Player {}", k + 1))
    }

    /// Players seated in the lobby.
    pub fn seated(&self) -> usize {
        self.lobby.seats.iter().flatten().count()
    }

    fn note_chat(&mut self, from: String, text: String) {
        self.chat.push((from, text, Instant::now()));
        if self.chat.len() > 8 {
            self.chat.remove(0);
        }
    }

    /// Once a tick: connections, lobby messages, chat, leaving.
    /// `colours`: how many armour colours there are.
    pub fn poll(&mut self, colours: u8) {
        self.poll_connect(colours);
        if self.host {
            self.poll_accept(colours);
        }
        self.poll_links(colours);
        self.poll_sent();
        self.punch();
        if self.host && self.dirty && self.in_lobby() {
            self.dirty = false;
            let m = Msg::Lobby(self.lobby.clone());
            let mut gone = Vec::new();
            for (slot, l) in self.links.iter_mut() {
                if l.send(&m).is_err() {
                    gone.push(*slot);
                }
            }
            for s in gone {
                self.drop_seat(s, "lost the connection");
            }
        }
        self.poll_drops();
    }

    /// In a running game: players whose PC has dropped out (the session
    /// timed them out or they left). Friend: the host gone ends it (back
    /// to their own game); anyone else plays on. Host: the seat is kept
    /// (the character stands by, unhurt) so they can join again.
    fn poll_drops(&mut self) {
        let Some(n) = self.net.as_ref() else { return };
        let gone = n.gone.clone();
        let shaky = n.shaky.clone();
        let running = n.running();
        if !self.host && gone.contains(&0) && self.ended.is_none() {
            self.ended = Some("Lost the connection to the host: back to your own game".into());
            return;
        }
        for h in shaky {
            if !self.told_shaky.contains(&h) && !gone.contains(&h) {
                self.told_shaky.push(h);
                self.notes.push(format!("Waiting for {}: no news from their PC", self.seat_name(h)));
            }
        }
        self.told_shaky.retain(|h| n.shaky.contains(h));
        for h in gone {
            if self.told_gone.contains(&h) {
                continue;
            }
            self.told_gone.push(h);
            if self.host {
                self.set_away(h, "dropped out");
            } else {
                self.notes.push(format!("{} dropped out", self.seat_name(h)));
            }
        }
        // Never reached over UDP (a router in the way).
        if !running && self.playing() && self.began.is_some_and(|t| t.elapsed().as_secs() >= UDP_SYNC_SECS) && self.ended.is_none() {
            self.ended = Some(if self.host {
                "Could not reach the other players' games (UDP blocked? the game port needs forwarding for UDP too)".into()
            } else {
                "Could not reach the host's game (UDP blocked? the host's game port needs forwarding for UDP too)".into()
            });
        }
    }

    /// Host: player `k` has dropped out of the running game: the seat is
    /// kept for them (or the next to join), the session lets them go.
    fn set_away(&mut self, k: usize, why: &str) {
        self.links.retain(|(s, _)| *s as usize != k);
        if let Some(n) = self.net.as_mut() {
            if !n.gone.contains(&k) {
                let _ = n.sess.disconnect_player(k);
                n.gone.push(k);
            }
        }
        if !self.told_gone.contains(&k) {
            self.told_gone.push(k);
        }
        let name = self.seat_name(k);
        if let Some(Some(seat)) = self.lobby.seats.get_mut(k) {
            if !seat.away {
                seat.away = true;
                self.dirty = true;
                self.notes.push(format!("{name} {why}: their seat is kept, they can join again"));
            }
        }
    }

    /// Host: hands the running game over again (someone came back, or
    /// dropped out while it was being sent). Everyone else stops and waits.
    fn regroup_all(&mut self, why: &str, newcomer: Option<u8>) {
        for (k, l) in self.links.iter_mut() {
            if Some(*k) != newcomer {
                let _ = l.send(&Msg::Regroup { why: why.to_string() });
            }
        }
        self.net = None;
        self.udp = lobby_udp(self.port);
        self.regroup = true;
        self.lobby.starting = true;
        self.phase = Phase::Starting;
    }

    fn poll_connect(&mut self, _colours: u8) {
        let Phase::Connecting(rx) = &self.phase else { return };
        let Ok(r) = rx.try_recv() else { return };
        match r {
            Ok((link, slot, host_udp)) => {
                self.me = slot as usize;
                self.host_udp = host_udp;
                self.links = vec![(0, link)];
                self.udp = lobby_udp(self.port);
                self.phase = Phase::Lobby;
                self.notes.push(format!("In the lobby as player {}", slot + 1));
            }
            Err(e) => self.ended = Some(format!("Could not join: {e}")),
        }
    }

    /// Host: new connections and their hellos.
    fn poll_accept(&mut self, colours: u8) {
        if let Some(l) = &self.listener {
            loop {
                match l.accept() {
                    Ok((s, _)) => {
                        if let Ok(link) = TcpLink::new(s) {
                            self.pending.push(Pending { link, since: Instant::now() });
                        }
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                    Err(e) => {
                        self.ended = Some(format!("Hosting stopped: {e}"));
                        return;
                    }
                }
            }
        }
        let mut still = Vec::new();
        for mut p in std::mem::take(&mut self.pending) {
            match p.link.poll() {
                Ok(Some(Msg::Hello { protocol, name, udp_port })) => {
                    // A running game: a kept seat (theirs by name, else the
                    // first), and the game is handed over again.
                    let running = matches!(self.phase, Phase::Playing);
                    let away = |s: &Option<Seat>| s.as_ref().is_some_and(|s| s.away);
                    let back = (1..SEATS).find(|&k| self.lobby.seats[k].as_ref().is_some_and(|s| s.away && s.name == clean_name(&name))).or_else(|| (1..SEATS).find(|&k| away(&self.lobby.seats[k])));
                    let free = if running { back } else { (1..SEATS).find(|&k| self.lobby.seats[k].is_none()) };
                    let why = if protocol != lobby::PROTOCOL {
                        Some("a different version of the game".to_string())
                    } else if running && free.is_none() {
                        Some("the game has already begun and every seat is taken".to_string())
                    } else if !matches!(self.phase, Phase::Lobby | Phase::Playing) {
                        Some("the game is being started: try again in a moment".to_string())
                    } else if free.is_none() {
                        Some("the lobby is full (4 players)".to_string())
                    } else {
                        None
                    };
                    if let Some(why) = why {
                        let _ = p.link.send(&Msg::Refused { why });
                        continue;
                    }
                    let slot = free.expect("free seat");
                    let name = clean_name(&name);
                    let ip = p.link.peer().map(|a| a.ip());
                    let colour = free_colour(&self.lobby.seats, colours);
                    if p.link.send(&Msg::Welcome { slot: slot as u8, config: SessionConfig::default(), udp_port: self.port }).is_err() {
                        continue;
                    }
                    let udp = ip.map(|ip| SocketAddr::new(ip, udp_port));
                    if running {
                        // Back in their seat: its colour, character, gear.
                        if let Some(Some(seat)) = self.lobby.seats.get_mut(slot) {
                            let was = std::mem::replace(&mut seat.name, name.clone());
                            seat.away = false;
                            seat.udp = udp;
                            self.notes.push(if was == name { format!("{name} is back: the game pauses while they load in") } else { format!("{name} takes {was}'s seat: the game pauses while they load in") });
                        }
                        self.links.push((slot as u8, p.link));
                        self.dirty = true;
                        self.regroup_all(&format!("{name} is joining"), Some(slot as u8));
                        // The newcomer's lobby screen: "on its way".
                        let m = Msg::Lobby(self.lobby.clone());
                        if let Some((_, l)) = self.links.iter_mut().find(|(k, _)| *k as usize == slot) {
                            let _ = l.send(&m);
                        }
                        continue;
                    }
                    self.lobby.seats[slot] = Some(Seat { name: name.clone(), colour, character: 0, gear: [0; 3], away: false, udp });
                    self.links.push((slot as u8, p.link));
                    self.dirty = true;
                    self.notes.push(format!("{name} joined the lobby"));
                }
                Ok(Some(_)) => {}
                Ok(None) if p.since.elapsed().as_secs() < 10 => still.push(p),
                _ => {}
            }
        }
        self.pending = still;
    }

    fn drop_seat(&mut self, slot: u8, why: &str) {
        self.links.retain(|(s, _)| *s != slot);
        if let Some(seat) = self.lobby.seats.get_mut(slot as usize).and_then(Option::take) {
            self.notes.push(format!("{} {why}", seat.name));
        }
        self.dirty = true;
    }

    /// Messages on every link.
    fn poll_links(&mut self, colours: u8) {
        // A hand-over thread holds the links meanwhile.
        if matches!(self.phase, Phase::Sending(_) | Phase::Connecting(_)) {
            return;
        }
        let mut msgs = Vec::new();
        let mut gone = Vec::new();
        for (slot, l) in self.links.iter_mut() {
            loop {
                match l.poll() {
                    Ok(Some(m)) => msgs.push((*slot, m)),
                    Ok(None) => break,
                    Err(_) => {
                        gone.push(*slot);
                        break;
                    }
                }
            }
        }
        for (slot, m) in msgs {
            match m {
                Msg::Chat { from, text } => {
                    if self.host {
                        // Passed on to everyone else.
                        let fwd = Msg::Chat { from: from.clone(), text: text.clone() };
                        for (s, l) in self.links.iter_mut() {
                            if *s != slot {
                                let _ = l.send(&fwd);
                            }
                        }
                    }
                    self.note_chat(from, text);
                }
                Msg::Bye => gone.push(slot),
                Msg::Lobby(st) if !self.host => {
                    if st.seats.get(self.me).is_some_and(Option::is_none) {
                        self.ended = Some("The host took you out of the lobby".into());
                    }
                    self.lobby = st;
                }
                Msg::SetName { name } if self.host => {
                    if let Some(Some(seat)) = self.lobby.seats.get_mut(slot as usize) {
                        seat.name = clean_name(&name);
                        self.dirty = true;
                    }
                }
                Msg::SetGear { gear } if self.host => {
                    if let Some(Some(seat)) = self.lobby.seats.get_mut(slot as usize) {
                        seat.gear = gear;
                        self.dirty = true;
                    }
                }
                Msg::SetCharacter { character } if self.host => {
                    if let Some(Some(seat)) = self.lobby.seats.get_mut(slot as usize) {
                        seat.character = character;
                        self.dirty = true;
                    }
                }
                Msg::SetColour { colour } if self.host => {
                    let taken = self.lobby.seats.iter().enumerate().any(|(k, s)| k != slot as usize && s.as_ref().is_some_and(|s| s.colour == colour));
                    if colour < colours && !taken {
                        if let Some(Some(seat)) = self.lobby.seats.get_mut(slot as usize) {
                            seat.colour = colour;
                        }
                    }
                    // Sent back either way (a refused pick snaps back).
                    self.dirty = true;
                }
                Msg::Regroup { why } if !self.host => {
                    self.net = None;
                    self.udp = lobby_udp(self.port);
                    self.told_gone.clear();
                    self.told_shaky.clear();
                    self.phase = Phase::Regroup;
                    self.notes.push(format!("{why}: the game pauses while they load in"));
                }
                Msg::Go { config, peers, snapshot, slot } if !self.host => match lobby::unpack(&snapshot) {
                    Ok(game) => {
                        self.players = config.players;
                        self.phase = Phase::Arrived(Box::new((config, peers, game, slot)));
                    }
                    Err(e) => self.ended = Some(format!("Could not load the host's game: {e}")),
                },
                _ => {}
            }
        }
        for slot in gone {
            if !self.host || slot == 0 {
                self.ended.get_or_insert_with(|| "The host left the game: back to your own game".into());
                self.links.clear();
            } else if self.config.is_some() {
                // A running game: the seat is kept.
                self.set_away(slot as usize, "left");
            } else {
                self.drop_seat(slot, "left");
            }
        }
    }

    /// Small UDP packets in the lobby, both ways, so each player's router
    /// lets the game's traffic in; the host notes where they come from.
    fn punch(&mut self) {
        let Some(u) = &self.udp else { return };
        let mut buf = [0u8; 64];
        while let Ok((n, from)) = u.recv_from(&mut buf) {
            if n == 5 && &buf[..4] == lobby::PUNCH && self.host {
                let slot = buf[4] as usize;
                if let Some(Some(seat)) = self.lobby.seats.get_mut(slot) {
                    if slot != 0 && seat.udp != Some(from) {
                        seat.udp = Some(from);
                        self.dirty = true;
                    }
                }
            }
        }
        if self.punched.is_some_and(|t| t.elapsed().as_millis() < 500) {
            return;
        }
        self.punched = Some(Instant::now());
        let msg = [lobby::PUNCH[0], lobby::PUNCH[1], lobby::PUNCH[2], lobby::PUNCH[3], self.me as u8];
        let mut to: Vec<SocketAddr> = self.lobby.seats.iter().enumerate().filter(|(k, _)| *k != self.me && *k != 0).filter_map(|(_, s)| s.as_ref().filter(|s| !s.away)?.udp).collect();
        if let Some(h) = self.host_addr {
            to.push(SocketAddr::new(h.ip(), self.host_udp));
        }
        for a in to {
            let _ = u.send_to(&msg, a);
        }
    }

    /// This player's name (host: at once; friend: asks the host).
    pub fn set_name(&mut self, name: &str) {
        self.name = clean_name(name);
        if self.host {
            if let Some(Some(s)) = self.lobby.seats.get_mut(0) {
                s.name = self.name.clone();
                self.dirty = true;
            }
        } else if let Some((_, l)) = self.links.first_mut() {
            let _ = l.send(&Msg::SetName { name: self.name.clone() });
        }
    }

    /// This player's colour: the next free one in direction `dir`.
    pub fn step_colour(&mut self, dir: i32, colours: u8) {
        let me = self.me;
        let Some(Some(cur)) = self.lobby.seats.get(me).cloned() else { return };
        let c = next_colour(&self.lobby.seats, me, cur.colour, dir, colours);
        if self.host {
            if let Some(Some(s)) = self.lobby.seats.get_mut(0) {
                s.colour = c;
                self.dirty = true;
            }
        } else {
            // Shown at once; the host's answer settles it.
            if let Some(Some(s)) = self.lobby.seats.get_mut(me) {
                s.colour = c;
            }
            if let Some((_, l)) = self.links.first_mut() {
                let _ = l.send(&Msg::SetColour { colour: c });
            }
        }
    }

    /// This player's character: `count` of them, the next one in
    /// direction `dir` (several players may pick the same).
    pub fn step_character(&mut self, dir: i32, count: u8) {
        let me = self.me;
        let Some(Some(cur)) = self.lobby.seats.get(me).cloned() else { return };
        let n = count.max(1) as i32;
        let c = (cur.character as i32 + dir).rem_euclid(n) as u8;
        if let Some(Some(s)) = self.lobby.seats.get_mut(me) {
            s.character = c;
        }
        if self.host {
            self.dirty = true;
        } else if let Some((_, l)) = self.links.first_mut() {
            let _ = l.send(&Msg::SetCharacter { character: c });
        }
    }

    /// This player's starting gear of kind `kind` (helmet, shoulder
    /// guard, shield): `count` choices, the next one in direction `dir`.
    pub fn step_gear(&mut self, kind: usize, dir: i32, count: u8) {
        let me = self.me;
        let Some(Some(cur)) = self.lobby.seats.get(me).cloned() else { return };
        let mut gear = cur.gear;
        let Some(v) = gear.get_mut(kind) else { return };
        *v = (*v as i32 + dir).rem_euclid(count.max(1) as i32) as u8;
        if let Some(Some(s)) = self.lobby.seats.get_mut(me) {
            s.gear = gear;
        }
        if self.host {
            self.dirty = true;
        } else if let Some((_, l)) = self.links.first_mut() {
            let _ = l.send(&Msg::SetGear { gear });
        }
    }

    /// Host: the mode picked in the lobby.
    pub fn set_mode(&mut self, mode: u8) {
        if self.host && self.lobby.mode != mode {
            self.lobby.mode = mode;
            self.dirty = true;
        }
    }

    /// Host: begins. Nobody else may join from now on; the game runs on
    /// this PC until it can be handed over ([`Online::send_game`]).
    pub fn begin(&mut self) {
        if !self.host || !matches!(self.phase, Phase::Lobby) {
            return;
        }
        // Seats packed (no gaps): the game's players 1..n.
        self.players = self.seated() as u8;
        self.lobby.starting = true;
        self.dirty = true;
        // The port stays open: anyone else is told the game has begun.
        self.phase = Phase::Starting;
    }

    /// The seats in play order (gaps closed): (old seat, seat).
    fn order(&self) -> Vec<(usize, Seat)> {
        self.lobby.seats.iter().enumerate().filter_map(|(k, s)| Some((k, s.clone()?))).collect()
    }

    /// Host: the session's settings for everyone.
    pub fn session_config(&self) -> SessionConfig {
        let o = self.order();
        SessionConfig {
            players: o.len() as u8,
            input_delay: INPUT_DELAY as u8,
            names: o.iter().map(|(_, s)| s.name.clone()).collect(),
            colours: Vec::new(),
            options: Vec::new(),
            colour_ids: o.iter().map(|(_, s)| s.colour).collect(),
            mode: self.lobby.mode,
            chars: o.iter().map(|(_, s)| s.character).collect(),
            gear: o.iter().map(|(_, s)| s.gear).collect(),
        }
    }

    /// Host: the game to hand over is ready (`start` from [`pack_start`]).
    pub fn send_game(&mut self, start: Vec<u8>) {
        if !matches!(self.phase, Phase::Starting) {
            return;
        }
        // Send the last lobby first (everyone sees "starting").
        self.poll(0);
        let cfg = self.session_config();
        let order = self.order();
        // Everyone's address by new player number (the host's own is
        // where the friend reached it).
        // Seats kept for someone who dropped out have nobody to reach: the
        // host plays them (an unplugged pad) and everyone lists them as
        // the host's.
        let addr_of = |old: usize| -> Option<SocketAddr> { order.iter().find(|(k, _)| *k == old).filter(|(_, s)| !s.away)?.1.udp };
        let new_of = |old: usize| order.iter().position(|(k, _)| *k == old).map(|p| p as u8);
        let mut links = Vec::new();
        for (slot, l) in std::mem::take(&mut self.links) {
            let me_new = new_of(slot as usize).unwrap_or(0);
            // The friend adds the host itself (where it reached it).
            let mut peers = Vec::new();
            for (k, (old, _)) in order.iter().enumerate() {
                if k as u8 == me_new || *old == 0 {
                    continue;
                }
                if let Some(a) = addr_of(*old) {
                    peers.push((k as u8, a));
                }
            }
            links.push((me_new, l, peers));
        }
        let (tx, rx) = channel();
        self.udp = None;
        self.net = None;
        let spawned = std::thread::Builder::new().name("online-send".into()).spawn(move || {
            let packed = lobby::pack(&start);
            let _ = tx.send(lobby::host_go(links, &cfg, &packed));
        });
        match spawned {
            Ok(_) => self.phase = Phase::Sending(rx),
            Err(e) => self.ended = Some(e.to_string()),
        }
    }

    /// Host: the hand-over finished? Starts the session when it has. A
    /// player who dropped out on the way gets their seat kept and the game
    /// is handed over again to the rest (their sessions would wait for
    /// them).
    fn poll_sent(&mut self) {
        let Phase::Sending(rx) = &self.phase else { return };
        let Ok((links, lost)) = rx.try_recv() else { return };
        // From now on seat = player number (the gaps closed).
        let order = self.order();
        let mut seats = seats_empty();
        for (k, (_, seat)) in order.iter().enumerate() {
            seats[k] = Some(seat.clone());
        }
        self.lobby.seats = seats;
        self.links = links;
        self.config = Some(self.session_config());
        if !lost.is_empty() {
            let mut names = Vec::new();
            for (k, why) in lost {
                println!("reforged: online: player {} dropped out while loading: {why}", k + 1);
                names.push(self.seat_name(k as usize));
                self.set_away(k as usize, "dropped out while loading");
            }
            self.regroup_all(&format!("{} dropped out while loading", names.join(", ")), None);
            return;
        }
        let peers: sor_net::session::Peers = self.lobby.seats.iter().enumerate().skip(1).filter_map(|(k, s)| Some((k, s.as_ref().filter(|s| !s.away)?.udp?))).collect();
        match sor_net::session::udp_game(self.port, self.players as usize, 0, &peers, INPUT_DELAY) {
            Ok(g) => {
                let names: Vec<String> = (1..self.players as usize).map(|k| self.seat_name(k)).collect();
                if self.regroup {
                    self.notes.push("Playing again".to_string());
                } else {
                    self.notes.push(format!("Playing with {}", names.join(", ")));
                }
                self.net = Some(g);
                self.regroup = false;
                self.lobby.starting = false;
                self.told_gone.clear();
                self.told_shaky.clear();
                // Kept seats count as gone (no news about them to give).
                for k in 1..self.players as usize {
                    if self.lobby.seats[k].as_ref().is_some_and(|s| s.away) {
                        self.told_gone.push(k);
                    }
                }
                self.began = Some(Instant::now());
                self.phase = Phase::Playing;
            }
            Err(e) => self.ended = Some(format!("The game could not start: {e}")),
        }
    }

    /// Friend: the game has been loaded; tells the host and starts the
    /// session. `peers`: the other players (new numbering).
    pub fn joined(&mut self, me: u8, config: SessionConfig, peers: Vec<(u8, SocketAddr)>) -> Result<(), String> {
        self.udp = None;
        self.me = me as usize;
        self.players = config.players;
        let mut p: sor_net::session::Peers = peers.iter().map(|(k, a)| (*k as usize, *a)).collect();
        if let Some(h) = self.host_addr {
            // The host, and any kept seat it plays meanwhile.
            let host = SocketAddr::new(h.ip(), self.host_udp);
            for k in 0..self.players as usize {
                if k != self.me && !p.iter().any(|x| x.0 == k) {
                    p.push((k, host));
                }
            }
        }
        let g = sor_net::session::udp_game(self.port, self.players as usize, self.me, &p, INPUT_DELAY)?;
        if let Some((_, l)) = self.links.first_mut() {
            l.send(&Msg::Ready)?;
        }
        self.notes.push(format!("Playing as player {}", self.me + 1));
        self.config = Some(config);
        self.net = Some(g);
        self.told_gone.clear();
        self.told_shaky.clear();
        self.began = Some(Instant::now());
        self.phase = Phase::Playing;
        Ok(())
    }

    /// Sends a chat line (also shown here).
    pub fn say(&mut self, text: &str) {
        let text: String = text.trim().chars().take(120).collect();
        if text.is_empty() {
            return;
        }
        for (_, l) in self.links.iter_mut() {
            let _ = l.send(&Msg::Chat { from: self.name.clone(), text: text.clone() });
        }
        let n = self.name.clone();
        self.note_chat(n, text);
    }

    /// Leaves (tells the others).
    pub fn leave(&mut self) {
        for (_, l) in self.links.iter_mut() {
            let _ = l.send(&Msg::Bye);
        }
        self.links.clear();
        self.net = None;
        self.ended.get_or_insert_with(|| "Left the online game".into());
    }

    /// One line for the overlay: who, ping, rollbacks.
    pub fn status(&self) -> String {
        match &self.phase {
            Phase::Connecting(_) => "Joining...".into(),
            Phase::Lobby => format!("In the lobby ({}/{SEATS})", self.seated()),
            Phase::Regroup => "Someone is joining: waiting for the game...".into(),
            Phase::Starting | Phase::Sending(_) | Phase::Arrived(_) if self.regroup || self.config.is_some() => "Someone is joining: handing the game over...".into(),
            Phase::Starting | Phase::Sending(_) | Phase::Arrived(_) => "Starting the game...".into(),
            Phase::Playing => {
                let others: Vec<String> = (0..self.players as usize)
                    .filter(|&k| k != self.me)
                    .map(|k| {
                        let name = self.config.as_ref().and_then(|c| c.names.get(k).cloned()).unwrap_or_else(|| format!("player {}", k + 1));
                        let away = self.net.as_ref().is_some_and(|n| n.gone.contains(&k) || n.empty.contains(&k)) || self.lobby.seats.get(k).and_then(|s| s.as_ref()).is_some_and(|s| s.away);
                        if away {
                            return format!("{name} (away)");
                        }
                        if self.net.as_ref().is_some_and(|n| n.shaky.contains(&k)) {
                            return format!("{name} (waiting...)");
                        }
                        let ping = self.net.as_ref().and_then(|n| n.ping_ms(k)).map_or("?".into(), |p| format!("{p} ms"));
                        format!("{name} {ping}")
                    })
                    .collect();
                let rb = self.net.as_ref().map_or(0, |n| n.stats.rollbacks);
                format!("Online with {}: {rb} rollbacks", others.join(", "))
            }
        }
    }

    /// One tick of play: sends this PC's input, runs the frames the
    /// session asks for. `None` while waiting for the others.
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

/// The lobby's UDP socket on the game port (non-blocking).
fn lobby_udp(port: u16) -> Option<UdpSocket> {
    let u = UdpSocket::bind(("0.0.0.0", port)).ok()?;
    u.set_nonblocking(true).ok()?;
    Some(u)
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

    /// Four PCs on this one: a host and three friends meet in the lobby,
    /// change names and colours, the host begins, the game goes to all,
    /// and everyone ends up playing with everyone.
    #[test]
    fn lobby_four_players() {
        let port = 47000 + (std::process::id() % 1000) as u16;
        let colours = 9;
        let mut host = Online::host(port, "Titus", colours).unwrap();
        let mut friends: Vec<Online> = Vec::new();
        let spin = |host: &mut Online, friends: &mut Vec<Online>, until: &dyn Fn(&Online, &[Online]) -> bool| {
            let end = Instant::now() + std::time::Duration::from_secs(20);
            while !until(host, friends) {
                assert!(Instant::now() < end, "timed out: host {} / {:?} seats {:?} friend seats {:?}", host.status(), friends.iter().map(|f| f.status()).collect::<Vec<_>>(), host.lobby.seats, friends.iter().map(|f| (f.me, f.lobby.seats.clone())).collect::<Vec<_>>());
                host.poll(colours);
                for f in friends.iter_mut() {
                    f.poll(colours);
                    assert!(f.ended.is_none(), "{:?}", f.ended);
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        };
        // One at a time, so the seats go in this order.
        for (i, n) in ["Marcus", "Livia", "Gaius"].iter().enumerate() {
            let mut o = Online::join("127.0.0.1", port, n).unwrap();
            // Each friend on its own UDP port (one PC).
            o.port = port + 1 + i as u16;
            friends.push(o);
            spin(&mut host, &mut friends, &|h, _| h.seated() == i + 2);
        }
        spin(&mut host, &mut friends, &|h, fs| h.seated() == 4 && fs.iter().all(|f| matches!(f.phase, Phase::Lobby) && f.seated() == 4));
        let cols: Vec<u8> = host.lobby.seats.iter().flatten().map(|s| s.colour).collect();
        assert_eq!(cols, vec![1, 2, 3, 4], "each gets its own colour");
        // Marcus wants Gold (taken by Gaius: 4): steps past it.
        friends[0].step_colour(1, colours); // 2 -> 3 taken -> 4 taken -> 5
        friends[1].set_name("Livia Drusilla");
        friends[1].step_character(-1, 17); // 0 -> 16 (wraps)
        friends[2].step_gear(0, 1, 4);
        friends[2].step_gear(2, -1, 2);
        host.step_gear(1, 1, 3);
        host.set_mode(1);
        spin(&mut host, &mut friends, &|h, fs| {
            h.lobby.seats[1].as_ref().is_some_and(|s| s.colour == 5)
                && h.lobby.seats[2].as_ref().is_some_and(|s| s.character == 16)
                && h.lobby.seats[3].as_ref().is_some_and(|s| s.gear == [1, 0, 1])
                && fs[0].lobby.seats[0].as_ref().is_some_and(|s| s.gear == [0, 1, 0])
                && h.lobby.seats[2].as_ref().is_some_and(|s| s.name == "Livia Drusilla")
                && fs.iter().all(|f| f.lobby.mode == 1 && f.lobby.seats[1].as_ref().is_some_and(|s| s.colour == 5))
        });
        // Every friend punched through: the host has their UDP addresses.
        spin(&mut host, &mut friends, &|h, _| h.lobby.seats.iter().skip(1).flatten().all(|s| s.udp.is_some_and(|a| a.port() > port)));
        host.begin();
        assert!(matches!(host.phase, Phase::Starting));
        let start = pack_start(b"the game", b"fe", &NetSettings::default());
        host.send_game(start.clone());
        spin(&mut host, &mut friends, &|_, fs| fs.iter().all(|f| matches!(f.phase, Phase::Arrived(_))));
        for f in friends.iter_mut() {
            let Phase::Arrived(x) = std::mem::replace(&mut f.phase, Phase::Lobby) else { unreachable!() };
            let (cfg, peers, data, me) = *x;
            assert_eq!(data, start);
            assert_eq!(cfg.players, 4);
            assert_eq!(cfg.names, vec!["Titus", "Marcus", "Livia Drusilla", "Gaius"]);
            assert_eq!(cfg.colour_ids, vec![1, 5, 3, 4]);
            assert_eq!(cfg.chars, vec![0, 0, 16, 0]);
            assert_eq!(cfg.gear, vec![[0, 1, 0], [0; 3], [0; 3], [1, 0, 1]]);
            assert_eq!(cfg.mode, 1);
            assert!(!peers.iter().any(|(p, _)| *p == me), "not its own peer");
            assert_eq!(peers.len(), 2, "the other two friends");
            f.joined(me, cfg, peers).unwrap();
        }
        spin(&mut host, &mut friends, &|h, _| h.playing());
        assert_eq!(host.links.len(), 3);
        // Chat goes round through the host.
        friends[2].say("ave");
        spin(&mut host, &mut friends, &|h, fs| h.chat.iter().any(|c| c.1 == "ave") && fs[0].chat.iter().any(|c| c.1 == "ave") && fs[1].chat.iter().any(|c| c.1 == "ave"));
        // A fifth is turned away.
        let mut late = Online::join("127.0.0.1", port, "Late").unwrap();
        let end = Instant::now() + std::time::Duration::from_secs(10);
        while late.ended.is_none() && Instant::now() < end {
            host.poll(colours);
            late.poll(colours);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(late.ended.as_deref().is_some_and(|e| e.contains("said no")), "{:?}", late.ended);
        drop(late);

        // Livia's PC drops out (no goodbye: the connection just closes).
        let livia = friends.remove(1);
        drop(livia);
        spin(&mut host, &mut friends, &|h, _| h.lobby.seats[2].as_ref().is_some_and(|s| s.away));
        assert!(host.playing(), "the host plays on");
        assert!(friends.iter().all(|f| f.playing() && f.ended.is_none()), "so do the others");
        assert!(host.status().contains("(away)"), "{}", host.status());
        // She comes back: her seat, the game handed over again to all.
        let mut back = Online::join("127.0.0.1", port, "Livia Drusilla").unwrap();
        back.port = port + 2;
        friends.insert(1, back);
        spin(&mut host, &mut friends, &|h, fs| h.regroup && matches!(fs[0].phase, Phase::Regroup) && matches!(fs[2].phase, Phase::Regroup) && matches!(fs[1].phase, Phase::Lobby));
        assert!(!friends[0].in_lobby(), "no lobby screen for those already playing");
        assert!(friends[1].in_lobby());
        assert_eq!(friends[1].me, 2, "her old seat");
        assert!(host.lobby.seats[2].as_ref().is_some_and(|s| !s.away && s.character == 16), "her character kept");
        let again = pack_start(b"the game, later", b"fe", &NetSettings::default());
        host.send_game(again.clone());
        spin(&mut host, &mut friends, &|_, fs| fs.iter().all(|f| matches!(f.phase, Phase::Arrived(_))));
        for f in friends.iter_mut() {
            let Phase::Arrived(x) = std::mem::replace(&mut f.phase, Phase::Lobby) else { unreachable!() };
            let (cfg, peers, data, me) = *x;
            assert_eq!(data, again);
            assert_eq!(cfg.players, 4);
            assert_eq!(peers.len(), 2);
            f.joined(me, cfg, peers).unwrap();
        }
        assert_eq!(friends.iter().map(|f| f.me).collect::<Vec<_>>(), vec![1, 2, 3]);
        spin(&mut host, &mut friends, &|h, _| h.playing());
        assert!(!host.regroup && host.lobby.seats.iter().flatten().all(|s| !s.away));
        assert!(host.net.as_ref().is_some_and(|n| n.empty.is_empty()));

        // Livia leaves properly this time (a goodbye); then comes back,
        // and Gaius drops while the game is being handed over: the others
        // get it again without him, his seat kept (the host plays it).
        friends[1].leave();
        friends.remove(1);
        spin(&mut host, &mut friends, &|h, _| h.lobby.seats[2].as_ref().is_some_and(|s| s.away));
        assert!(host.playing());
        let gaius = friends.remove(1);
        let mut back = Online::join("127.0.0.1", port, "Livia Drusilla").unwrap();
        back.port = port + 2;
        friends.push(back);
        let mut gaius = gaius;
        let end = Instant::now() + std::time::Duration::from_secs(20);
        while !(host.regroup && matches!(friends[1].phase, Phase::Lobby) && friends[1].me == 2 && matches!(gaius.phase, Phase::Regroup)) {
            assert!(Instant::now() < end, "regroup: host {} gaius {}", host.status(), gaius.status());
            host.poll(colours);
            gaius.poll(colours);
            for f in friends.iter_mut() {
                f.poll(colours);
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let third = pack_start(b"third", b"fe", &NetSettings::default());
        host.send_game(third.clone());
        drop(gaius);
        // The two who load it start playing; then hear it comes again.
        spin(&mut host, &mut friends, &|_, fs| fs.iter().all(|f| matches!(&f.phase, Phase::Arrived(x) if x.2 == third)));
        for f in friends.iter_mut() {
            let Phase::Arrived(x) = std::mem::replace(&mut f.phase, Phase::Lobby) else { unreachable!() };
            let (cfg, peers, _, me) = *x;
            f.joined(me, cfg, peers).unwrap();
        }
        spin(&mut host, &mut friends, &|h, fs| h.lobby.seats[3].as_ref().is_some_and(|s| s.away) && h.regroup && matches!(h.phase, Phase::Starting) && fs.iter().all(|f| matches!(f.phase, Phase::Regroup)));
        let fourth = pack_start(b"fourth", b"fe", &NetSettings::default());
        host.send_game(fourth.clone());
        spin(&mut host, &mut friends, &|_, fs| fs.iter().all(|f| matches!(&f.phase, Phase::Arrived(x) if x.2 == fourth)));
        for f in friends.iter_mut() {
            let Phase::Arrived(x) = std::mem::replace(&mut f.phase, Phase::Lobby) else { unreachable!() };
            let (cfg, peers, _, me) = *x;
            // Gaius's seat is listed as the host's.
            assert_eq!(peers.len(), 1, "{peers:?}");
            f.joined(me, cfg, peers).unwrap();
        }
        spin(&mut host, &mut friends, &|h, _| h.playing());
        assert_eq!(host.net.as_ref().map(|n| n.empty.clone()), Some(vec![3]));

        // The host leaves: everyone is told and goes back to their own game.
        host.leave();
        let end = Instant::now() + std::time::Duration::from_secs(10);
        while friends.iter().any(|f| f.ended.is_none()) && Instant::now() < end {
            for f in friends.iter_mut() {
                f.poll(colours);
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        for f in &friends {
            assert!(f.ended.as_deref().is_some_and(|e| e.contains("host left")), "{:?}", f.ended);
        }
    }

    #[test]
    fn colours_never_shared() {
        let seat = |c| Some(Seat { name: "x".into(), colour: c, character: 0, gear: [0; 3], away: false, udp: None });
        let seats = vec![seat(1), seat(2), None, seat(4)];
        assert_eq!(free_colour(&seats, 9), 3);
        // Player 1 (seat 0, Blue) steps right: Red and ... 2 taken, so 3.
        assert_eq!(next_colour(&seats, 0, 1, 1, 9), 3);
        assert_eq!(next_colour(&seats, 0, 1, -1, 9), 0);
        assert_eq!(next_colour(&seats, 3, 4, -1, 9), 3);
        let full: Vec<_> = (0..9).map(seat).collect();
        assert_eq!(next_colour(&full, 0, 0, 1, 9), 0, "nothing free: stays");
        assert_eq!(clean_name("  "), "Player");
        assert_eq!(clean_name("a very long name indeed"), "a very long name");
    }
}
