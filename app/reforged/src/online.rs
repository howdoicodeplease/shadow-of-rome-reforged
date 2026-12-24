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
use std::time::{Duration, Instant};

use sor_net::lobby::{self, Link, LobbyState, Msg, Seat, SessionConfig, TcpLink};
use sor_net::relay::{Hub, PeerAddr};
use std::sync::Arc;
use sor_net::{NetGame, NetInput};
use sor_platform::{Reader, Writer};

/// The port hosts listen on unless controls.ini says otherwise (TCP for
/// the hand-over and chat, UDP for the game).
pub const DEFAULT_PORT: u16 = 7777;
/// Frames of input delay (each side's presses take effect this many
/// frames later, so fewer guesses go wrong).
pub const INPUT_DELAY: usize = 2;
/// zstd level the game is packed at for a hand-over (~0.3 s for 36 MB).
const HANDOVER_LEVEL: i32 = 12;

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
    pub pause_modern: bool,
    pub draw_distance: u32,
    /// Detailed people at any distance (`Display::people_detail`).
    pub people_detail: bool,
    pub circle_back: bool,
    pub shake: u32,
    pub sub_size: u8,
    pub sub_back: u8,
    /// Culling cone (wide, tall) of the host's picture shape.
    pub cull: (f32, f32),
    /// The game's "do not switch off" save boxes shown.
    pub card_messages: bool,
    /// Guard sight (`sor_machine::guard_sight::Level` as u8).
    pub guard_sight: u8,
    /// Guards notice the player gradually (`Display::guard_notice`).
    pub guard_notice: bool,
    /// Their alarm spreads by shouting (`Display::guard_alarm`).
    pub guard_alarm: bool,
}

impl NetSettings {
    pub fn encode(&self) -> Vec<u8> {
        let mut w = Writer::new();
        w.u8(4);
        w.bool(self.instant_fades);
        w.u32(self.blood_pools);
        w.bool(self.fast_decompress);
        w.u8(self.octavian);
        w.bool(self.octavian_cutscenes);
        w.bool(self.octavian_recap);
        w.bool(self.octavian_coins);
        w.bool(self.title_modern);
        w.bool(self.pause_modern);
        w.u32(self.draw_distance);
        w.bool(self.people_detail);
        w.bool(self.circle_back);
        w.u32(self.shake);
        w.u8(self.sub_size);
        w.u8(self.sub_back);
        w.u32(self.cull.0.to_bits());
        w.u32(self.cull.1.to_bits());
        w.bool(self.card_messages);
        w.u8(self.guard_sight);
        w.bool(self.guard_notice);
        w.bool(self.guard_alarm);
        w.buf
    }

    pub fn decode(b: &[u8]) -> Result<NetSettings, String> {
        let e = |e: sor_platform::SnapError| format!("settings: {e:?}");
        let mut r = Reader::new(b);
        if r.u8().map_err(e)? != 4 {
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
            pause_modern: r.bool().map_err(e)?,
            draw_distance: r.u32().map_err(e)?,
            people_detail: r.bool().map_err(e)?,
            circle_back: r.bool().map_err(e)?,
            shake: r.u32().map_err(e)?,
            sub_size: r.u8().map_err(e)?,
            sub_back: r.u8().map_err(e)?,
            cull: (f32::from_bits(r.u32().map_err(e)?), f32::from_bits(r.u32().map_err(e)?)),
            card_messages: r.bool().map_err(e)?,
            guard_sight: r.u8().map_err(e)?,
            guard_notice: r.bool().map_err(e)?,
            guard_alarm: r.bool().map_err(e)?,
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
type Joined = Result<(Box<dyn Link>, u8, u16), String>;

/// Ask the router to open the game port (F1 "Open port on router"),
/// read when a session starts.
pub static ROUTER: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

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
    Sending(Receiver<(Vec<(u8, Box<dyn Link>)>, Vec<(u8, String)>, Vec<String>)>),
    /// Friend: the host's game arrived (settings, peers, game, this PC's
    /// seat); loaded on the game thread.
    Arrived(Box<(SessionConfig, Vec<(u8, PeerAddr)>, Vec<u8>, u8)>),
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
    link: Box<dyn Link>,
    since: Instant,
    /// Their hello (protocol, name, UDP port), when it has to wait: a
    /// running game is being handed over just now.
    hello: Option<(u32, String, u16)>,
}

/// How long a new host waits for the others to follow when the host left.
const FOLLOW_TIME: Duration = Duration::from_secs(12);
/// How long a hand-over waits to learn which friends reach each other.
const PUNCH_TIME: Duration = Duration::from_secs(3);
/// How long a friend may hear nothing from another before the host is
/// asked to pass their packets on.
const CANT_REACH: Duration = Duration::from_secs(3);
/// How often the lobby connection carries something (routers forget a
/// connection that stays quiet through a long game).
const ALIVE_EVERY: Duration = Duration::from_secs(20);

pub struct Online {
    pub host: bool,
    pub phase: Phase,
    /// This PC's UDP port for the game (host: also its TCP port).
    pub port: u16,
    pub name: String,
    pub net: Option<NetGame<PeerAddr>>,
    /// Host: everyone's link by seat. Friend: the host's (seat 0).
    pub links: Vec<(u8, Box<dyn Link>)>,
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
    /// Friend: where the host's game is reached (its UDP address, or its
    /// relay id when joined through Steam).
    host_peer: Option<PeerAddr>,
    /// Steam's relay (or the test stand-in), when this session uses it.
    pub hub: Option<Arc<Hub>>,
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
    /// Friend: the host asked which memory pages this PC holds (the game
    /// thread answers with [`Online::send_have`]).
    pub want_have: bool,
    /// Friend: this PC's game memory as its page hashes were sent (the
    /// host's game arrives as the difference from it).
    basis: Option<Vec<u8>>,
    /// Desyncs already acted on, and when the game was last put right.
    desyncs_seen: u64,
    last_resync: Option<Instant>,
    /// Friend: the host's seat (player 1 unless the first host left) and
    /// every other player's address (to reach a new host).
    host_seat: usize,
    peer_addrs: sor_net::session::Peers,
    /// The router asked to open this PC's game port (UPnP), and what it
    /// said last (told once).
    router: Option<sor_net::upnp::PortOpener>,
    router_told: Option<sor_net::upnp::RouterState>,
    /// The game ended and the lobby is up again: the game thread puts this
    /// PC's own title (or game) back.
    pub home: bool,
    /// A game just begun from the lobby: the shared frames run so far,
    /// until it has something to show (the lobby stays in view: this PC's
    /// last picture is still its old title).
    pub fresh: Option<u32>,
    /// Two or more other PCs are in the session: nobody is dropped from a
    /// running session, a new one is started without them (see
    /// [`sor_net::session::udp_game`]).
    mesh: bool,
    /// Friend: the seats whose lobby packets arrive here (a bit each).
    heard_here: u8,
    /// Host: the same for each friend, as they last said.
    heard: [u8; SEATS],
    /// Host: friends whose packets for each other go through this PC (a
    /// bit for each other seat, both ways).
    through: [u8; SEATS],
    /// Host: since when the coming hand-over waits (see
    /// [`Online::settled`]), and until when for the old host's friends.
    hold: Option<Instant>,
    follow: Option<Instant>,
    /// Friend: when the host asked for was last told of a player who
    /// cannot be reached, and since when the host itself has been.
    told_reach: Option<Instant>,
    host_since: Option<Instant>,
    alive: Instant,
}

/// The bits of `m` moved to their seats' new places: bit `k` of the result
/// is bit `order[k]` of `m`.
fn moved(m: u8, order: &[usize]) -> u8 {
    order.iter().enumerate().fold(0, |a, (k, old)| a | (m >> old & 1) << k)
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
        seats[0] = Some(Seat { name: o.name.clone(), colour: free_colour(&seats, colours), character: 0, gear: [0; 3], team: 0, away: false, udp: None });
        o.lobby = LobbyState { seats, mode: 0, ..Default::default() };
        // Steam (when it runs): friends behind routers that let nothing in
        // can join through it.
        match sor_net::relay::start() {
            Ok(h) => {
                let me = h.relay.name_of(h.relay.me()).unwrap_or_else(|| h.relay.me().to_string());
                println!("reforged: online: {} relay on: friends join steam:{me}", h.relay.kind());
                o.notes.push(format!("Friends on {} can also join: steam:{me}", h.relay.kind()));
                o.hub = Some(h);
            }
            Err(e) => println!("reforged: online: no relay ({e})"),
        }
        Ok(o)
    }

    /// Starts joining the host at `address` ("1.2.3.4:7777", a name, or
    /// an address without a port for the default one).
    pub fn join(address: &str, port: u16, name: &str) -> Result<Online, String> {
        let a = address.trim();
        if a.is_empty() {
            return Err("type the host's address first".into());
        }
        if let Some(who) = a.strip_prefix("steam:").or_else(|| a.strip_prefix("Steam:")) {
            return Online::join_relay(who.trim(), port, name);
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
                let _ = tx.send(lobby::lobby_join(addr, &n, udp).map(|(l, s, u)| (Box::new(l) as Box<dyn Link>, s, u)));
            })
            .map_err(|e| e.to_string())?;
        let mut o = Online::new(false, Phase::Connecting(rx), udp, name);
        o.host_addr = Some(addr);
        o.notes.push(format!("Joining {addr}..."));
        Ok(o)
    }

    /// Starts joining a host through Steam: `who` is their Steam name (a
    /// friend) or Steam id.
    fn join_relay(who: &str, port: u16, name: &str) -> Result<Online, String> {
        let hub = sor_net::relay::start()?;
        let id = hub.relay.find(who).ok_or_else(|| format!("no {} friend called {who}", hub.relay.kind()))?;
        Online::join_hub(hub, id, who, port, name)
    }

    fn join_hub(hub: Arc<Hub>, id: u64, who: &str, port: u16, name: &str) -> Result<Online, String> {
        let (tx, rx) = channel();
        let n = clean_name(name);
        let udp = free_udp(port);
        let h = Arc::clone(&hub);
        std::thread::Builder::new()
            .name("online-join".into())
            .spawn(move || {
                let r = lobby::relay_join(h, id, &n, udp).map(|(l, s, u)| (Box::new(l) as Box<dyn Link>, s, u));
                let _ = tx.send(r);
            })
            .map_err(|e| e.to_string())?;
        let mut o = Online::new(false, Phase::Connecting(rx), udp, name);
        o.host_peer = Some(PeerAddr::Relay(id));
        o.hub = Some(hub);
        o.notes.push(format!("Joining {who} through Steam..."));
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
            lobby: LobbyState { seats: seats_empty(), mode: 0, ..Default::default() },
            dirty: true,
            udp: None,
            punched: None,
            host_addr: None,
            host_udp: port,
            host_peer: None,
            hub: None,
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
            want_have: false,
            basis: None,
            desyncs_seen: 0,
            last_resync: None,
            host_seat: 0,
            peer_addrs: Vec::new(),
            // Everyone's port: the host's for the lobby and the game, a
            // friend's for the game (and for hosting if the host leaves).
            router: ROUTER.load(std::sync::atomic::Ordering::Relaxed).then(|| sor_net::upnp::PortOpener::start(port)),
            router_told: None,
            home: false,
            fresh: None,
            mesh: false,
            heard_here: 0,
            heard: [0; SEATS],
            through: [0; SEATS],
            hold: None,
            follow: None,
            told_reach: None,
            host_since: None,
            alive: Instant::now(),
        }
    }

    /// The game runs (no hand-over going on).
    pub fn playing(&self) -> bool {
        matches!(self.phase, Phase::Playing)
    }

    /// The lobby screen is up (connecting, choosing, starting, loading).
    /// Not while a running game is handed over again (a note says so).
    pub fn in_lobby(&self) -> bool {
        !self.playing() && !self.regroup && self.config.is_none()
    }

    /// The game in memory is (or is about to be) the one everyone shares:
    /// nothing in it may depend on this PC alone. (A new game the host is
    /// still making ready counts too.)
    pub fn shared(&self) -> bool {
        self.config.is_some() || !matches!(self.phase, Phase::Connecting(_) | Phase::Lobby)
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
        self.poll_router();
        self.poll_connect(colours);
        if self.host {
            self.poll_accept(colours);
        }
        self.poll_links(colours);
        self.poll_sent();
        self.punch();
        self.keep_alive();
        // In a running game too: the friends need everyone's place and
        // address when the host leaves.
        if self.host && self.dirty && matches!(self.phase, Phase::Lobby | Phase::Starting | Phase::Playing) {
            self.dirty = false;
            let m = Msg::Lobby(self.lobby.clone());
            let mut gone = Vec::new();
            for (slot, l) in self.links.iter_mut() {
                if l.send(&m).is_err() {
                    gone.push(*slot);
                }
            }
            // (In a running game the link's end is seen when it is read,
            // and the seat kept.)
            if self.config.is_none() {
                for s in gone {
                    self.drop_seat(s, "lost the connection");
                }
            }
        }
        self.poll_drops();
        self.poll_desync();
    }

    fn keep_alive(&mut self) {
        if self.alive.elapsed() < ALIVE_EVERY {
            return;
        }
        self.alive = Instant::now();
        for (_, l) in self.links.iter_mut() {
            // A broken connection shows when it is read.
            let _ = l.send(&Msg::Alive);
        }
    }

    /// The games drifted apart (the session's checksums differ): the host
    /// hands its game over anew to everyone (only what differs is sent,
    /// so it takes a moment); a friend asks the host to.
    fn poll_desync(&mut self) {
        let Some(n) = self.net.as_ref() else { return };
        if n.stats.desyncs <= self.desyncs_seen {
            return;
        }
        self.desyncs_seen = n.stats.desyncs;
        let frame = n.sess.current_frame();
        if self.host {
            self.resync(&format!("the games drifted apart at frame {frame}"));
        } else if let Some((_, l)) = self.links.first_mut() {
            let _ = l.send(&Msg::Desync { frame });
        }
    }

    /// Host: puts every game right again (at most every 5 s).
    fn resync(&mut self, why: &str) {
        if !self.host || !self.playing() || self.last_resync.is_some_and(|t| t.elapsed().as_secs() < 5) {
            return;
        }
        self.last_resync = Some(Instant::now());
        println!("reforged: online: resync: {why}");
        self.notes.push("The games drifted apart: putting them right...".into());
        self.regroup_all("Putting the games right", None);
    }

    /// Friend: answers the host's [`Msg::Prepare`] with the page hashes of
    /// `ram` (this PC's game memory, unchanged until the game arrives).
    pub fn send_have(&mut self, ram: &[u8]) {
        self.want_have = false;
        let hashes = sor_net::delta::page_hashes(ram);
        self.basis = Some(ram.to_vec());
        if let Some((_, l)) = self.links.first_mut() {
            if let Err(e) = l.send(&Msg::Have { hashes }) {
                self.ended = Some(format!("Lost the connection to the host: {e}"));
            }
        }
    }

    /// The router's answer about the game port, said once.
    fn poll_router(&mut self) {
        use sor_net::upnp::RouterState;
        let Some(st) = self.router.as_ref().map(|r| r.state()) else { return };
        if st == RouterState::Asking || self.router_told.as_ref() == Some(&st) {
            return;
        }
        match &st {
            RouterState::Open(ip) => {
                println!("reforged: online: router opened port {} (TCP+UDP){}", self.port, ip.map(|i| format!(", internet address {i}")).unwrap_or_default());
                if self.host {
                    self.notes.push(match ip {
                        Some(i) => format!("Your router opened port {}: friends join {i}:{}", self.port, self.port),
                        None => format!("Your router opened port {}", self.port),
                    });
                }
            }
            RouterState::Failed(why) => {
                println!("reforged: online: router did not open port {}: {why}", self.port);
                if self.host {
                    self.notes.push(format!("Your router did not open port {} by itself: friends outside your home need it forwarded (TCP and UDP)", self.port));
                }
            }
            RouterState::Asking => {}
        }
        self.router_told = Some(st);
    }

    /// Friend, in a running game: the host has left. The first player
    /// still playing becomes the host and the game goes on: their PC
    /// takes the others' links (they join it again, which hands the game
    /// over once more so everyone is in step) and keeps the old host's
    /// seat for them (they can join back). Needs that player's game port
    /// reachable by the others (as the first host's was).
    fn migrate(&mut self) {
        let old = self.host_seat;
        let old_name = self.seat_name(old);
        let gone: Vec<usize> = self.net.as_ref().map(|n| [n.gone.clone(), n.silent(sor_net::session::DISCONNECT_TIMEOUT)].concat()).unwrap_or_default();
        let alive = |k: usize| k != old && !gone.contains(&k) && self.lobby.seats.get(k).and_then(|s| s.as_ref()).is_some_and(|s| !s.away);
        let Some(new) = (0..SEATS).find(|&k| alive(k)) else {
            self.ended = Some("The host left the game: back to your own game".into());
            return;
        };
        let others = (0..SEATS).any(|k| k != self.me && alive(k));
        // The old host's PC is not waited for (8 s) by anyone. (With more
        // players left a new session begins instead.)
        if let Some(n) = self.net.as_mut().filter(|_| !others) {
            n.let_go(old);
        }
        if new == self.me {
            let l = match TcpListener::bind(("0.0.0.0", self.port)).and_then(|l| l.set_nonblocking(true).map(|_| l)) {
                Ok(l) => l,
                Err(e) => {
                    self.ended = Some(format!("The host left and this PC could not take over (port {}: {e}): back to your own game", self.port));
                    return;
                }
            };
            println!("reforged: online: the host left: this PC hosts the game now (port {})", self.port);
            self.host = true;
            self.listener = Some(l);
            self.host_addr = None;
            // Everyone else joins again (their seats wait for them).
            self.told_gone = (0..SEATS).filter(|&k| k != self.me && !alive(k)).collect();
            for (k, s) in self.lobby.seats.iter_mut().enumerate() {
                if let Some(s) = s.as_mut().filter(|_| k != self.me) {
                    s.away = true;
                }
            }
            self.dirty = true;
            self.notes.push(format!("{old_name} left: you host the game now"));
            (self.heard, self.through) = ([0; SEATS], [0; SEATS]);
            if others || self.net.is_none() {
                // The game waits for them to follow, then starts again
                // with everyone who did.
                self.regroup_all("The host left", None);
                self.follow = Some(Instant::now() + FOLLOW_TIME);
            }
            return;
        }
        // (Their real address: this PC may have reached them through the
        // old host.)
        let direct = self.peer_addrs.iter().find(|(k, a)| *k == new && !matches!(a, PeerAddr::Via(_))).map(|(_, a)| *a);
        let Some(addr) = direct.or_else(|| self.lobby.seats[new].as_ref().and_then(|s| s.udp)) else {
            self.ended = Some("The host left the game: back to your own game".into());
            return;
        };
        let name = self.seat_name(new);
        println!("reforged: online: the host left: joining {name} at {addr}");
        let (tx, rx) = channel();
        let n = self.name.clone();
        let udp = self.port;
        self.net = None;
        let hub = self.hub.clone();
        let spawned = std::thread::Builder::new().name("online-join".into()).spawn(move || {
            let r = match (addr, hub) {
                (PeerAddr::Ip(a), _) => lobby::lobby_join(a, &n, udp).map(|(l, s, u)| (Box::new(l) as Box<dyn Link>, s, u)),
                (PeerAddr::Relay(id), Some(h)) => lobby::relay_join(h, id, &n, udp).map(|(l, s, u)| (Box::new(l) as Box<dyn Link>, s, u)),
                (PeerAddr::Relay(_), None) => Err("no Steam here".into()),
                (PeerAddr::Via(_), _) => Err("no address".into()),
            };
            let _ = tx.send(r);
        });
        if spawned.is_err() {
            self.ended = Some("The host left the game: back to your own game".into());
            return;
        }
        match addr {
            PeerAddr::Ip(a) => {
                self.host_addr = Some(a);
                self.host_peer = None;
            }
            PeerAddr::Relay(_) => {
                self.host_addr = None;
                self.host_peer = Some(addr);
            }
            PeerAddr::Via(_) => {}
        }
        self.phase = Phase::Connecting(rx);
        self.notes.push(format!("{old_name} left: {name} hosts the game now, joining..."));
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
        let lost_host = gone.contains(&self.host_seat) || self.mesh && n.silent(sor_net::session::DISCONNECT_TIMEOUT).contains(&self.host_seat);
        if !self.host && lost_host && self.ended.is_none() {
            self.links.clear();
            self.migrate();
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
        if self.mesh && self.playing() && self.poll_mesh() {
            return;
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

    /// In a session with two or more other PCs: players nothing arrives
    /// from. The host starts again without them; a friend who misses
    /// another friend asks the host to pass their packets on. True when
    /// the session is over.
    fn poll_mesh(&mut self) -> bool {
        let Some(n) = self.net.as_ref() else { return true };
        let since = self.began.map_or(Duration::ZERO, |t| t.elapsed());
        let there = |s: &Option<Seat>| s.as_ref().is_some_and(|s| !s.away);
        let missing: Vec<usize> = (0..self.players as usize).filter(|k| *k != self.me && there(&self.lobby.seats[*k]) && !n.reached.contains(k)).collect();
        if self.host {
            let mut lost = n.silent(sor_net::session::DISCONNECT_TIMEOUT);
            // Never reached at all, while someone else was.
            if since.as_secs() >= UDP_SYNC_SECS / 2 && missing.len() < self.links.len() {
                lost.extend(&missing);
            }
            lost.retain(|&k| there(&self.lobby.seats[k]));
            if lost.is_empty() {
                return false;
            }
            let names: Vec<String> = lost.iter().map(|&k| self.seat_name(k)).collect();
            for k in lost {
                self.set_away(k, "dropped out");
            }
            self.regroup_all(&format!("{} dropped out", names.join(", ")), None);
            return true;
        }
        // The host's own word on who is there comes first.
        let host_fine = n.reached.contains(&self.host_seat) && !n.shaky.contains(&self.host_seat);
        if !host_fine {
            self.host_since = None;
            return false;
        }
        let host_for = self.host_since.get_or_insert_with(Instant::now).elapsed();
        if host_for < CANT_REACH || self.told_reach.is_some_and(|t| t.elapsed() < CANT_REACH) {
            return false;
        }
        let quiet = n.silent(CANT_REACH);
        if let Some(k) = quiet.into_iter().chain(missing).find(|&k| there(&self.lobby.seats[k])) {
            self.told_reach = Some(Instant::now());
            if let Some((_, l)) = self.links.first_mut() {
                let _ = l.send(&Msg::CantReach { seat: k as u8 });
            }
        }
        false
    }

    /// Host: `a` and `b` are friends who reach each other themselves.
    fn direct(&self, a: usize, b: usize) -> bool {
        let udp = |k: usize| self.lobby.seats[k].as_ref().and_then(|s| s.udp);
        match (udp(a), udp(b)) {
            (Some(PeerAddr::Relay(_)), Some(PeerAddr::Relay(_))) => true,
            (Some(PeerAddr::Ip(_)), Some(PeerAddr::Ip(_))) => self.heard[a] >> b & 1 != 0 && self.heard[b] >> a & 1 != 0,
            _ => false,
        }
    }

    /// Host: everything is known that a hand-over needs: a new host's
    /// friends have followed it (or taken too long), and which friends
    /// reach each other.
    pub fn settled(&mut self) -> bool {
        if !self.host || !matches!(self.phase, Phase::Starting) {
            return true;
        }
        if let Some(until) = self.follow {
            let gone = self.told_gone.clone();
            let waited_for = self.lobby.seats.iter().enumerate().any(|(k, s)| s.as_ref().is_some_and(|s| s.away) && !gone.contains(&k));
            if waited_for && Instant::now() < until {
                return false;
            }
            self.follow = None;
            self.hold = None;
        }
        let since = *self.hold.get_or_insert_with(Instant::now);
        let ip = |k: usize| self.lobby.seats[k].as_ref().is_some_and(|s| !s.away && matches!(s.udp, Some(PeerAddr::Ip(_))));
        let unknown = (0..SEATS).any(|a| (0..a).any(|b| a != self.me && b != self.me && ip(a) && ip(b) && self.through[a] >> b & 1 == 0 && !self.direct(a, b)));
        !unknown || since.elapsed() >= PUNCH_TIME
    }

    /// Host: friend `a` hears nothing from friend `b`, though both are
    /// here: their packets go through this PC from now on.
    fn pass_on(&mut self, a: usize, b: usize) {
        let ok = |k: usize| k < SEATS && k != self.me && self.lobby.seats[k].as_ref().is_some_and(|s| !s.away) && self.net.as_ref().is_some_and(|n| !n.shaky.contains(&k));
        if !self.playing() || a == b || !ok(a) || !ok(b) || self.through[a] >> b & 1 != 0 {
            return;
        }
        self.through[a] |= 1 << b;
        self.through[b] |= 1 << a;
        let why = format!("{} and {} cannot reach each other: they play through the host", self.seat_name(a), self.seat_name(b));
        println!("reforged: online: {why}");
        self.notes.push(why.clone());
        self.regroup_all(&why, None);
    }

    /// Host: player `k` has dropped out of the running game: the seat is
    /// kept for them (or the next to join), the session lets them go.
    fn set_away(&mut self, k: usize, why: &str) {
        if let Some((_, l)) = self.links.iter_mut().find(|(s, _)| *s as usize == k) {
            let _ = l.send(&Msg::Dropped { why: "nothing was heard from this PC for too long: join again to play on".into() });
        }
        self.links.retain(|(s, _)| *s as usize != k);
        if let Some(n) = self.net.as_mut().filter(|_| !self.mesh) {
            n.let_go(k);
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

    /// The lobby is what's on screen, not the shared game.
    pub fn home_screen(&self) -> bool {
        self.fresh.is_some() || (self.config.is_none() && !self.playing())
    }

    /// Host: the game has gone back to its title: everyone to the lobby.
    pub fn to_lobby(&mut self) {
        if !self.host || !self.playing() {
            return;
        }
        // Seats kept for players who dropped out are free again.
        for s in self.lobby.seats.iter_mut() {
            if s.as_ref().is_some_and(|s| s.away) {
                *s = None;
            }
        }
        // The host sits in the first seat again (it may have taken the
        // game over from another).
        let me = std::mem::replace(&mut self.me, 0);
        self.lobby.seats.swap(0, me);
        for (slot, l) in self.links.iter_mut() {
            if *slot == 0 {
                *slot = me as u8;
            }
            let _ = l.send(&Msg::ToLobby { seat: *slot });
        }
        self.lobby_again();
    }

    /// The session is over, the connections stay: as before it began.
    fn lobby_again(&mut self) {
        println!("reforged: online: the game is over: back to the lobby");
        self.net = None;
        self.config = None;
        self.settings = None;
        self.regroup = false;
        self.lobby.starting = false;
        self.told_gone.clear();
        self.told_shaky.clear();
        self.began = None;
        self.want_have = false;
        self.basis = None;
        self.desyncs_seen = 0;
        self.last_resync = None;
        self.udp = lobby_udp(self.port);
        self.phase = Phase::Lobby;
        self.dirty = true;
        self.home = true;
        self.fresh = None;
        self.host_seat = 0;
        self.mesh = false;
        self.heard_here = 0;
        (self.heard, self.through) = ([0; SEATS], [0; SEATS]);
        (self.hold, self.follow) = (None, None);
        self.notes.push("Back in the lobby".into());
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
        self.hold = None;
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
                if let Some(h) = self.host_addr {
                    self.host_peer = Some(PeerAddr::Ip(SocketAddr::new(h.ip(), host_udp)));
                }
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
                            self.pending.push(Pending { link: Box::new(link), since: Instant::now(), hello: None });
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
        // Players reaching this PC through Steam.
        if let Some(h) = &self.hub {
            for l in h.newcomers() {
                self.pending.push(Pending { link: Box::new(l), since: Instant::now(), hello: None });
            }
        }
        let mut still = Vec::new();
        for mut p in std::mem::take(&mut self.pending) {
            let msg = match p.hello.take() {
                Some((protocol, name, udp_port)) => Ok(Some(Msg::Hello { protocol, name, udp_port })),
                None => p.link.poll(),
            };
            match msg {
                // A running game on its way to the others: right after.
                Ok(Some(Msg::Hello { protocol, name, udp_port })) if self.config.is_some() && matches!(self.phase, Phase::Sending(_)) => {
                    p.hello = Some((protocol, name, udp_port));
                    still.push(p);
                }
                Ok(Some(Msg::Hello { protocol, name, udp_port })) => {
                    // A running game: a kept seat (theirs by name, else the
                    // first), and the game is handed over again. (Several
                    // may come at once: a new host's friends.)
                    let again = self.regroup && matches!(self.phase, Phase::Starting);
                    let running = self.playing() || again;
                    let away = |s: &Option<Seat>| s.as_ref().is_some_and(|s| s.away);
                    let me = self.me;
                    let back = (0..SEATS).filter(|&k| k != me).find(|&k| self.lobby.seats[k].as_ref().is_some_and(|s| s.away && s.name == clean_name(&name))).or_else(|| (0..SEATS).filter(|&k| k != me).find(|&k| away(&self.lobby.seats[k])));
                    let free = if running { back } else { (0..SEATS).find(|&k| k != me && self.lobby.seats[k].is_none()) };
                    let why = if protocol != lobby::PROTOCOL {
                        Some("a different version of the game".to_string())
                    } else if running && free.is_none() {
                        Some(if self.lobby.seats.iter().any(|s| s.is_none()) { "the game has already begun: join when they are back in the lobby" } else { "the game has already begun and every seat is taken" }.to_string())
                    } else if !running && !matches!(self.phase, Phase::Lobby) {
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
                    let from = p.link.peer();
                    let colour = free_colour(&self.lobby.seats, colours);
                    if p.link.send(&Msg::Welcome { slot: slot as u8, config: SessionConfig::default(), udp_port: self.port }).is_err() {
                        continue;
                    }
                    // Their game: the UDP port they named at their IP, or
                    // their relay id.
                    let udp = from.map(|a| match a {
                        PeerAddr::Ip(a) => PeerAddr::Ip(SocketAddr::new(a.ip(), udp_port)),
                        r => r,
                    });
                    if running {
                        // Back in their seat: its colour, character, gear.
                        if let Some(Some(seat)) = self.lobby.seats.get_mut(slot) {
                            let was = std::mem::replace(&mut seat.name, name.clone());
                            seat.away = false;
                            seat.udp = udp;
                            self.notes.push(if was == name { format!("{name} is back: the game pauses while they load in") } else { format!("{name} takes {was}'s seat: the game pauses while they load in") });
                        }
                        // (Another PC than before, perhaps.)
                        let bit = 1u8 << slot;
                        for k in 0..SEATS {
                            self.heard[k] &= if k == slot { 0 } else { !bit };
                            self.through[k] &= if k == slot { 0 } else { !bit };
                        }
                        self.hold = None;
                        self.links.push((slot as u8, p.link));
                        self.dirty = true;
                        if !again {
                            self.regroup_all(&format!("{name} is joining"), Some(slot as u8));
                        }
                        // The newcomer's lobby screen: "on its way".
                        let m = Msg::Lobby(self.lobby.clone());
                        if let Some((_, l)) = self.links.iter_mut().find(|(k, _)| *k as usize == slot) {
                            let _ = l.send(&m);
                        }
                        continue;
                    }
                    self.lobby.seats[slot] = Some(Seat { name: name.clone(), colour, character: 0, gear: [0; 3], team: 0, away: false, udp });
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
                    Err(e) => {
                        println!("reforged: online: link to player {} lost: {e}", *slot + 1);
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
                Msg::Bye => {
                    println!("reforged: online: player {} said goodbye", slot + 1);
                    gone.push(slot);
                }
                Msg::Lobby(st) if !self.host => {
                    if st.seats.get(self.me).is_some_and(Option::is_none) {
                        self.ended = Some("The host took you out of the lobby".into());
                    }
                    // A player at a new address: whether their packets
                    // arrive has to show again.
                    let udp = |l: &LobbyState, k: usize| l.seats.get(k).and_then(|s| s.as_ref()).and_then(|s| s.udp);
                    for k in 0..SEATS {
                        if udp(&st, k) != udp(&self.lobby, k) {
                            self.heard_here &= !(1 << k);
                        }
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
                Msg::SetTeam { team } if self.host => {
                    if let Some(Some(seat)) = self.lobby.seats.get_mut(slot as usize) {
                        seat.team = team & 1;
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
                    self.notes.push(format!("{why}: one moment"));
                }
                Msg::ToLobby { seat } if !self.host => {
                    self.lobby_again();
                    self.me = seat as usize;
                }
                Msg::CantReach { seat } if self.host => self.pass_on(slot as usize, seat as usize),
                Msg::Dropped { why } if !self.host => {
                    self.ended.get_or_insert_with(|| format!("Taken out of the game: {why}"));
                }
                Msg::Prepare if !self.host => self.want_have = true,
                Msg::Desync { frame } if self.host => self.resync(&format!("player {} saw the games drift apart at frame {frame}", slot + 1)),
                Msg::Go { config, peers, snapshot, slot } if !self.host => match sor_net::delta::decode(&snapshot, self.basis.as_deref().unwrap_or(&[])) {
                    Ok(game) => {
                        self.basis = None;
                        println!("reforged: online: the host's game arrived ({} KB sent, {} KB whole)", snapshot.len() / 1024, game.len() / 1024);
                        self.players = config.players;
                        self.phase = Phase::Arrived(Box::new((config, peers, game, slot)));
                    }
                    Err(e) => self.ended = Some(format!("Could not load the host's game: {e}")),
                },
                _ => {}
            }
        }
        // (A goodbye and the closed link after it come as one.)
        let mut gone = gone;
        gone.sort_unstable();
        gone.dedup();
        let mut left = Vec::new();
        for slot in gone {
            if !self.host && matches!(self.phase, Phase::Playing | Phase::Regroup) && self.ended.is_none() {
                // The host left a running game: someone else carries on
                // hosting it.
                self.links.clear();
                self.migrate();
            } else if !self.host {
                self.ended.get_or_insert_with(|| "The host left the game: back to your own game".into());
                self.links.clear();
            } else if self.config.is_some() {
                // A running game: the seat is kept.
                left.push(self.seat_name(slot as usize));
                self.set_away(slot as usize, "left");
            } else {
                self.drop_seat(slot, "left");
            }
        }
        if self.mesh && self.playing() && !left.is_empty() {
            self.regroup_all(&format!("{} left", left.join(", ")), None);
        }
    }

    /// Small UDP packets in the lobby, both ways, so each player's router
    /// lets the game's traffic in; the host notes where they come from.
    fn punch(&mut self) {
        let Some(u) = &self.udp else { return };
        let mut buf = [0u8; 64];
        while let Ok((n, from)) = u.recv_from(&mut buf) {
            if n != 6 || &buf[..4] != lobby::PUNCH || buf[4] as usize >= SEATS {
                continue;
            }
            let slot = buf[4] as usize;
            if !self.host {
                // (From where the others have them: else it is an old one.)
                if self.lobby.seats[slot].as_ref().is_some_and(|s| s.udp == Some(PeerAddr::Ip(from))) {
                    self.heard_here |= 1 << slot;
                }
            } else if slot != self.me {
                self.heard[slot] = buf[5];
                if let Some(Some(seat)) = self.lobby.seats.get_mut(slot) {
                    if seat.udp != Some(PeerAddr::Ip(from)) {
                        seat.udp = Some(PeerAddr::Ip(from));
                        self.dirty = true;
                    }
                }
            }
        }
        if self.punched.is_some_and(|t| t.elapsed().as_millis() < 500) {
            return;
        }
        self.punched = Some(Instant::now());
        let msg = [lobby::PUNCH[0], lobby::PUNCH[1], lobby::PUNCH[2], lobby::PUNCH[3], self.me as u8, self.heard_here];
        let mut to: Vec<SocketAddr> = self
            .lobby
            .seats
            .iter()
            .enumerate()
            .filter(|(k, _)| *k != self.me)
            .filter_map(|(_, s)| match s.as_ref().filter(|s| !s.away)?.udp? {
                PeerAddr::Ip(a) => Some(a),
                PeerAddr::Relay(_) | PeerAddr::Via(_) => None,
            })
            .collect();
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
            if let Some(Some(s)) = self.lobby.seats.get_mut(self.me) {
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
            if let Some(Some(s)) = self.lobby.seats.get_mut(self.me) {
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

    /// This player's other side (Team Fights).
    pub fn swap_team(&mut self) {
        let me = self.me;
        let Some(Some(s)) = self.lobby.seats.get_mut(me) else { return };
        s.team = 1 - (s.team & 1);
        let team = s.team;
        if self.host {
            self.dirty = true;
        } else if let Some((_, l)) = self.links.first_mut() {
            let _ = l.send(&Msg::SetTeam { team });
        }
    }

    /// Host: Team Fights' fighters a side and arena.
    pub fn set_teams(&mut self, size: u8, place: u8) {
        if self.host && (self.lobby.team_size, self.lobby.team_place) != (size, place) {
            (self.lobby.team_size, self.lobby.team_place) = (size, place);
            self.dirty = true;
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
            host: o.iter().position(|(k, _)| *k == self.me).unwrap_or(0) as u8,
            input_delay: INPUT_DELAY as u8,
            names: o.iter().map(|(_, s)| s.name.clone()).collect(),
            colours: Vec::new(),
            options: Vec::new(),
            colour_ids: o.iter().map(|(_, s)| s.colour).collect(),
            mode: self.lobby.mode,
            chars: o.iter().map(|(_, s)| s.character).collect(),
            gear: o.iter().map(|(_, s)| s.gear).collect(),
            teams: o.iter().map(|(_, s)| s.team & 1).collect(),
            team_size: self.lobby.team_size,
            team_place: self.lobby.team_place,
        }
    }

    /// Host: the game to hand over is ready (`start` from [`pack_start`]).
    pub fn send_game(&mut self, start: Vec<u8>, phase: usize) {
        if !matches!(self.phase, Phase::Starting) {
            return;
        }
        // Send the last lobby first (everyone sees "starting").
        self.poll(0);
        let cfg = self.session_config();
        let order = self.order();
        let hub_old = self.me;
        // Everyone's address by new player number (the host's own is
        // where the friend reached it).
        // Seats kept for someone who dropped out have nobody to reach: the
        // host plays them (an unplugged pad) and everyone lists them as
        // the host's.
        let addr_of = |old: usize| -> Option<PeerAddr> { order.iter().find(|(k, _)| *k == old).filter(|(_, s)| !s.away)?.1.udp };
        let new_of = |old: usize| order.iter().position(|(k, _)| *k == old).map(|p| p as u8);
        // Friends who are not known to reach each other play through this
        // PC (and stay so: no more waiting to find out).
        for a in (0..SEATS).filter(|&a| a != hub_old) {
            for b in (0..a).filter(|&b| b != hub_old) {
                if addr_of(a).is_some() && addr_of(b).is_some() && !self.direct(a, b) {
                    self.through[a] |= 1 << b;
                    self.through[b] |= 1 << a;
                    println!("reforged: online: {} and {} play through this PC", self.seat_name(a), self.seat_name(b));
                }
            }
        }
        let mut links = Vec::new();
        for (slot, l) in std::mem::take(&mut self.links) {
            let me_new = new_of(slot as usize).unwrap_or(0);
            // The friend adds the host itself (where it reached it).
            let mut peers = Vec::new();
            for (k, (old, _)) in order.iter().enumerate() {
                if k as u8 == me_new || *old == hub_old {
                    continue;
                }
                if let Some(a) = addr_of(*old) {
                    let through = self.through[slot as usize] >> *old & 1 != 0;
                    peers.push((k as u8, if through { PeerAddr::Via(k as u8) } else { a }));
                }
            }
            links.push((me_new, l, peers));
        }
        let (tx, rx) = channel();
        self.udp = None;
        self.net = None;
        let spawned = std::thread::Builder::new().name("online-send".into()).spawn(move || {
            let _ = tx.send(lobby::host_go(links, &cfg, &start, phase, HANDOVER_LEVEL));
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
        let Ok((links, lost, log)) = rx.try_recv() else { return };
        for l in log {
            println!("reforged: online: hand-over: {l}");
        }
        // From now on seat = player number (the gaps closed).
        let order = self.order();
        self.me = order.iter().position(|(k, _)| *k == self.me).unwrap_or(0);
        let mut seats = seats_empty();
        for (k, (_, seat)) in order.iter().enumerate() {
            seats[k] = Some(seat.clone());
        }
        self.lobby.seats = seats;
        let old: Vec<usize> = order.iter().map(|(k, _)| *k).collect();
        self.heard = std::array::from_fn(|k| old.get(k).map_or(0, |&o| moved(self.heard[o], &old)));
        self.through = std::array::from_fn(|k| old.get(k).map_or(0, |&o| moved(self.through[o], &old)));
        // Everyone learns the new numbering (they need it if this PC goes).
        self.dirty = true;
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
        let me = self.me;
        let peers: sor_net::session::Peers = self.lobby.seats.iter().enumerate().filter(|(k, _)| *k != me).filter_map(|(k, s)| Some((k, s.as_ref().filter(|s| !s.away)?.udp?))).collect();
        match sor_net::session::udp_game(self.port, self.players as usize, me, true, &peers, INPUT_DELAY, self.hub.clone(), sor_net::relay::Routes { me: me as u8, host: None, players: peers.iter().map(|(k, a)| (*k as u8, *a)).collect() }) {
            Ok(g) => {
                self.mesh = sor_net::session::other_pcs(&peers) > 1;
                let names: Vec<String> = (0..self.players as usize).filter(|&k| k != me).map(|k| self.seat_name(k)).collect();
                if self.regroup {
                    self.notes.push("Playing again".to_string());
                } else {
                    self.notes.push(format!("Playing with {}", names.join(", ")));
                }
                self.net = Some(g);
                self.fresh = (!self.regroup).then_some(0);
                self.regroup = false;
                self.lobby.starting = false;
                self.told_gone.clear();
                self.told_shaky.clear();
                // Kept seats count as gone (no news about them to give).
                for k in (0..self.players as usize).filter(|&k| k != me) {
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
    pub fn joined(&mut self, me: u8, config: SessionConfig, peers: Vec<(u8, PeerAddr)>) -> Result<(), String> {
        self.udp = None;
        self.me = me as usize;
        self.players = config.players;
        let mut p: sor_net::session::Peers = peers.iter().map(|(k, a)| (*k as usize, *a)).collect();
        if let Some(host) = self.host_peer {
            // The host, and any kept seat it plays meanwhile.
            for k in 0..self.players as usize {
                if k != self.me && !p.iter().any(|x| x.0 == k) {
                    p.push((k, host));
                }
            }
        }
        self.host_seat = config.host as usize;
        // Who sits where now (the gaps closed): their packets arrive.
        self.heard_here = peers.iter().filter(|(_, a)| !matches!(a, PeerAddr::Via(_))).fold(0, |m, (k, _)| m | 1 << k);
        // Someone plays through Steam: this PC reaches them that way too.
        if self.hub.is_none() && p.iter().any(|(_, a)| matches!(a, PeerAddr::Relay(_))) {
            self.hub = Some(sor_net::relay::start().map_err(|e| format!("another player plays through Steam, but here: {e}"))?);
        }
        let g = sor_net::session::udp_game(self.port, self.players as usize, self.me, false, &p, INPUT_DELAY, self.hub.clone(), sor_net::relay::Routes { me, host: self.host_peer, players: Vec::new() })?;
        self.mesh = sor_net::session::other_pcs(&p) > 1;
        (self.told_reach, self.host_since) = (None, None);
        self.peer_addrs = p;
        if let Some((_, l)) = self.links.first_mut() {
            l.send(&Msg::Ready)?;
        }
        self.notes.push(format!("Playing as player {}", self.me + 1));
        self.fresh = self.config.is_none().then_some(0);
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
            Phase::Regroup => "One moment: waiting for the game...".into(),
            Phase::Starting | Phase::Sending(_) | Phase::Arrived(_) if self.regroup || self.config.is_some() => "One moment: handing the game over...".into(),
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
            Ok(s) => {
                if let Some(n) = self.fresh.as_mut() {
                    *n += s.outs.len() as u32;
                }
                Some(s.outs)
            }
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
        let s = NetSettings { instant_fades: true, blood_pools: 300, octavian: 2, cull: (1.5, 1.0), sub_size: 2, people_detail: true, guard_notice: true, guard_alarm: true, ..Default::default() };
        assert_eq!(NetSettings::decode(&s.encode()).unwrap(), s);
        let p = pack_start(b"game", b"fe", &s);
        let (g, f, t) = unpack_start(&p).unwrap();
        assert_eq!((g.as_slice(), f.as_slice(), t), (&b"game"[..], &b"fe"[..], s));
    }

    /// Four PCs on this one: a host and three friends meet in the lobby,
    /// change names and colours, the host begins, the game goes to all,
    /// and everyone ends up playing with everyone.
    /// The game ends (Quit): everyone is back in the lobby on the same
    /// connection, and another game can begin from there.
    #[test]
    fn back_to_the_lobby_and_again() {
        let port = 48000 + (std::process::id() % 1000) as u16;
        let mut host = Online::host(port, "Titus", 9).unwrap();
        let mut friend = Online::join("127.0.0.1", port, "Marcus").unwrap();
        friend.port = port + 1;
        let spin = |host: &mut Online, friend: &mut Online, until: &dyn Fn(&Online, &Online) -> bool| {
            let end = Instant::now() + std::time::Duration::from_secs(20);
            while !until(host, friend) {
                assert!(Instant::now() < end, "timed out: host {} / friend {}", host.status(), friend.status());
                for o in [&mut *host, &mut *friend] {
                    o.poll(9);
                    if o.want_have {
                        o.send_have(&[]);
                    }
                    assert!(o.ended.is_none(), "{:?}", o.ended);
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        };
        let udp = |h: &Online| h.lobby.seats[1].as_ref().is_some_and(|s| s.udp.is_some());
        for round in 0..2 {
            spin(&mut host, &mut friend, &|h, f| h.seated() == 2 && f.seated() == 2 && matches!(f.phase, Phase::Lobby) && !f.lobby.starting && udp(h));
            host.begin();
            let start = pack_start(b"the game", b"fe", &NetSettings::default());
            host.send_game(start.clone(), 0);
            spin(&mut host, &mut friend, &|_, f| matches!(f.phase, Phase::Arrived(_)));
            let Phase::Arrived(x) = std::mem::replace(&mut friend.phase, Phase::Lobby) else { unreachable!() };
            let (cfg, peers, data, me) = *x;
            assert_eq!(data, start, "round {round}");
            friend.joined(me, cfg, peers).unwrap();
            spin(&mut host, &mut friend, &|h, _| h.playing());
            assert!(!host.home && !friend.home);
            host.to_lobby();
            spin(&mut host, &mut friend, &|h, f| h.in_lobby() && f.in_lobby());
            assert!(std::mem::take(&mut host.home) && std::mem::take(&mut friend.home), "each PC puts its own title back");
            assert!(host.net.is_none() && friend.net.is_none() && friend.config.is_none());
        }
    }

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
                    f.poll(colours); if f.want_have { f.send_have(&[]); }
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
        friends[1].swap_team();
        host.set_teams(5, 3);
        host.set_mode(1);
        spin(&mut host, &mut friends, &|h, fs| {
            h.lobby.seats[1].as_ref().is_some_and(|s| s.colour == 5)
                && h.lobby.seats[2].as_ref().is_some_and(|s| s.character == 16)
                && h.lobby.seats[3].as_ref().is_some_and(|s| s.gear == [1, 0, 1])
                && fs.iter().all(|f| (f.lobby.team_size, f.lobby.team_place) == (5, 3) && f.lobby.seats[2].as_ref().is_some_and(|s| s.team == 1))
                && fs[0].lobby.seats[0].as_ref().is_some_and(|s| s.gear == [0, 1, 0])
                && h.lobby.seats[2].as_ref().is_some_and(|s| s.name == "Livia Drusilla")
                && fs.iter().all(|f| f.lobby.mode == 1 && f.lobby.seats[1].as_ref().is_some_and(|s| s.colour == 5))
        });
        // Every friend punched through: the host has their UDP addresses.
        spin(&mut host, &mut friends, &|h, _| h.lobby.seats.iter().skip(1).flatten().all(|s| s.udp.is_some_and(|a| matches!(a, PeerAddr::Ip(a) if a.port() > port))));
        host.begin();
        assert!(matches!(host.phase, Phase::Starting));
        let start = pack_start(b"the game", b"fe", &NetSettings::default());
        // (As the game does: once it is known who reaches whom.)
        while !host.settled() {
            spin(&mut host, &mut friends, &|_, _| true);
            host.poll(colours);
            friends.iter_mut().for_each(|f| f.poll(colours));
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        host.send_game(start.clone(), 0);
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
            assert_eq!((cfg.teams.clone(), cfg.team_size, cfg.team_place), (vec![0, 0, 1, 0], 5, 3));
            assert!(!peers.iter().any(|(p, _)| *p == me), "not its own peer");
            assert_eq!(peers.len(), 2, "the other two friends");
            assert!(peers.iter().all(|(_, a)| matches!(a, PeerAddr::Ip(_))), "straight to each other: {peers:?}");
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
            late.poll(colours); if late.want_have { late.send_have(&[]); }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(late.ended.as_deref().is_some_and(|e| e.contains("said no")), "{:?}", late.ended);
        drop(late);

        // Livia's PC drops out (no goodbye: the connection just closes).
        let livia = friends.remove(1);
        drop(livia);
        spin(&mut host, &mut friends, &|h, _| h.lobby.seats[2].as_ref().is_some_and(|s| s.away));
        // The host starts again with the others (see `mesh`).
        assert!(host.regroup && matches!(host.phase, Phase::Starting), "{}", host.status());
        // She comes back meanwhile: her seat, the game for all of them.
        let mut back = Online::join("127.0.0.1", port, "Livia Drusilla").unwrap();
        back.port = port + 2;
        friends.insert(1, back);
        spin(&mut host, &mut friends, &|h, fs| h.regroup && matches!(fs[0].phase, Phase::Regroup) && matches!(fs[2].phase, Phase::Regroup) && matches!(fs[1].phase, Phase::Lobby));
        assert!(!friends[0].in_lobby(), "no lobby screen for those already playing");
        assert!(friends[1].in_lobby());
        assert_eq!(friends[1].me, 2, "her old seat");
        assert!(host.lobby.seats[2].as_ref().is_some_and(|s| !s.away && s.character == 16), "her character kept");
        let again = pack_start(b"the game, later", b"fe", &NetSettings::default());
        host.send_game(again.clone(), 0);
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
        assert!(host.regroup && matches!(host.phase, Phase::Starting));
        let gaius = friends.remove(1);
        let mut back = Online::join("127.0.0.1", port, "Livia Drusilla").unwrap();
        back.port = port + 2;
        friends.push(back);
        let mut gaius = gaius;
        let end = Instant::now() + std::time::Duration::from_secs(20);
        while !(host.regroup && matches!(friends[1].phase, Phase::Lobby) && friends[1].me == 2 && matches!(gaius.phase, Phase::Regroup)) {
            assert!(Instant::now() < end, "regroup: host {} gaius {}", host.status(), gaius.status());
            host.poll(colours);
            gaius.poll(colours); if gaius.want_have { gaius.send_have(&[]); }
            for f in friends.iter_mut() {
                f.poll(colours); if f.want_have { f.send_have(&[]); }
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let third = pack_start(b"third", b"fe", &NetSettings::default());
        host.send_game(third.clone(), 0);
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
        host.send_game(fourth.clone(), 0);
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
        assert!(host.status().contains("(away)"), "{}", host.status());

        // The host leaves: the first player still playing hosts the game
        // from now on, the other joins it again (the game is handed over
        // once more), and the old host can come back to their seat.
        let old_name = host.name.clone();
        host.leave();
        drop(host);
        let pump = |fs: &mut Vec<Online>| {
            for f in fs.iter_mut() {
                f.poll(colours);
                if f.want_have {
                    f.send_have(&[]);
                }
                assert!(f.ended.is_none(), "{:?}", f.ended);
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        };
        let wait = |fs: &mut Vec<Online>, what: &str, until: &dyn Fn(&[Online]) -> bool| {
            let end = Instant::now() + std::time::Duration::from_secs(20);
            while !until(fs) {
                assert!(Instant::now() < end, "{what}: {:?}", fs.iter().map(|f| (f.host, f.me, f.status())).collect::<Vec<_>>());
                pump(fs);
            }
        };
        wait(&mut friends, "a new host", &|fs| fs.iter().any(|f| f.host) && fs.iter().any(|f| !f.host && matches!(f.phase, Phase::Lobby | Phase::Regroup)));
        let h = friends.iter().position(|f| f.host).unwrap();
        assert_eq!(friends[h].me, 1, "the first player left hosts");
        wait(&mut friends, "regroup", &|fs| fs[h].regroup && matches!(fs[h].phase, Phase::Starting));
        let fifth = pack_start(b"fifth", b"fe", &NetSettings::default());
        friends[h].send_game(fifth.clone(), 0);
        wait(&mut friends, "fifth", &|fs| fs.iter().all(|f| f.host || matches!(&f.phase, Phase::Arrived(x) if x.2 == fifth)));
        for f in friends.iter_mut().filter(|f| !f.host) {
            let Phase::Arrived(x) = std::mem::replace(&mut f.phase, Phase::Lobby) else { unreachable!() };
            let (cfg, peers, _, me) = *x;
            f.joined(me, cfg, peers).unwrap();
            assert_eq!(f.host_seat, 1, "the new host plays player 2");
        }
        wait(&mut friends, "playing", &|fs| fs[h].playing());
        // The old host comes back into player 1's seat.
        let mut back = Online::join(&format!("127.0.0.1:{}", friends[h].port), port, &old_name).unwrap();
        back.port = port + 10;
        friends.push(back);
        wait(&mut friends, "old host back", &|fs| fs[h].regroup && matches!(fs[h].phase, Phase::Starting) && fs.last().is_some_and(|b| b.me == 0));
    }

    /// Four play and the host leaves: one friend hosts, both others follow
    /// into one game, and no one is left out.
    #[test]
    fn host_leaves_four_players() {
        let port = 45000 + (std::process::id() % 1000) as u16;
        let mut all = vec![Online::host(port, "Titus", 9).unwrap()];
        let step = |all: &mut Vec<Online>| {
            for o in all.iter_mut() {
                o.poll(9);
                if o.want_have {
                    o.send_have(&[]);
                }
                assert!(o.ended.is_none(), "{:?}", o.ended);
                // What the game does with a game that arrived.
                if matches!(o.phase, Phase::Arrived(_)) {
                    let Phase::Arrived(x) = std::mem::replace(&mut o.phase, Phase::Lobby) else { unreachable!() };
                    let (cfg, peers, _, me) = *x;
                    o.joined(me, cfg, peers).unwrap();
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        };
        let wait = |all: &mut Vec<Online>, what: &str, until: &dyn Fn(&[Online]) -> bool| {
            let end = Instant::now() + std::time::Duration::from_secs(30);
            while !until(all) {
                assert!(Instant::now() < end, "{what}: {:?}", all.iter().map(|f| (f.host, f.me, f.status())).collect::<Vec<_>>());
                step(all);
            }
        };
        for (i, n) in ["Marcus", "Livia", "Gaius"].iter().enumerate() {
            let mut o = Online::join("127.0.0.1", port, n).unwrap();
            o.port = port + 1 + i as u16;
            all.push(o);
            wait(&mut all, "joining", &|a| a[0].seated() == i + 2);
        }
        wait(&mut all, "addresses", &|a| a[0].lobby.seats.iter().flatten().skip(1).all(|s| s.udp.is_some()) && a.iter().skip(1).all(|f| f.seated() == 4));
        all[0].begin();
        let game = pack_start(b"game", b"fe", &NetSettings::default());
        all[0].send_game(game.clone(), 0);
        wait(&mut all, "playing", &|a| a.iter().all(|o| o.playing()));
        let mut host = all.remove(0);
        host.leave();
        drop(host);
        wait(&mut all, "a new host", &|a| a.iter().any(|o| o.host && o.regroup && matches!(o.phase, Phase::Starting)));
        assert_eq!(all.iter().filter(|o| o.host).count(), 1, "one new host");
        let h = all.iter().position(|o| o.host).unwrap();
        // As the game does: only once it is known who is still there.
        let end = Instant::now() + std::time::Duration::from_secs(30);
        while !all[h].settled() {
            assert!(Instant::now() < end, "never settled");
            step(&mut all);
        }
        all[h].send_game(game, 0);
        wait(&mut all, "playing on", &|a| a.iter().all(|o| o.playing()));
        let net = all[h].net.as_ref().unwrap();
        assert_eq!(net.empty, vec![0], "only the first host's seat is empty");
        assert!(all.iter().all(|o| o.lobby.seats[0].as_ref().is_some_and(|s| s.away)));
    }

    #[test]
    fn lobby_through_relay() {
        use sor_net::relay::UdpRelay;
        let port = 46000 + (std::process::id() % 1000) as u16;
        let colours = 9;
        let base = 700 + (std::process::id() % 100) as u64 * 2;
        let mut host = Online::host(port, "Titus", colours).unwrap();
        host.hub = Some(Hub::new(Box::new(UdpRelay::new(base).unwrap())));
        let hub = Hub::new(Box::new(UdpRelay::new(base + 1).unwrap()));
        let mut f = Online::join_hub(hub, base, "host", port + 1, "Marcus").unwrap();
        f.port = port + 1;
        let end = Instant::now() + std::time::Duration::from_secs(20);
        let mut step = |host: &mut Online, f: &mut Online| {
            assert!(Instant::now() < end, "host {} friend {}", host.status(), f.status());
            host.poll(colours);
            f.poll(colours);
            if f.want_have {
                f.send_have(&[]);
            }
            assert!(f.ended.is_none(), "{:?}", f.ended);
            std::thread::sleep(std::time::Duration::from_millis(5));
        };
        while !(host.seated() == 2 && matches!(f.phase, Phase::Lobby) && f.seated() == 2) {
            step(&mut host, &mut f);
        }
        assert_eq!(host.lobby.seats[1].as_ref().and_then(|s| s.udp), Some(PeerAddr::Relay(base + 1)));
        host.begin();
        let game = pack_start(b"relay", b"fe", &NetSettings::default());
        host.send_game(game.clone(), 0);
        while !matches!(&f.phase, Phase::Arrived(x) if x.2 == game) {
            step(&mut host, &mut f);
        }
        let Phase::Arrived(x) = std::mem::replace(&mut f.phase, Phase::Lobby) else { unreachable!() };
        let (cfg, peers, _, me) = *x;
        f.joined(me, cfg, peers).unwrap();
        while !(host.playing() && f.playing()) {
            step(&mut host, &mut f);
        }
        // The sessions reach each other through the relay.
        let end2 = Instant::now() + std::time::Duration::from_secs(20);
        while !(host.net.as_ref().is_some_and(|n| n.running()) && f.net.as_ref().is_some_and(|n| n.running())) {
            assert!(Instant::now() < end2, "sessions never synced");
            for o in [&mut host, &mut f] {
                if let Some(n) = o.net.as_mut() {
                    n.sess.poll_remote_clients();
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    #[test]
    fn colours_never_shared() {
        let seat = |c| Some(Seat { name: "x".into(), colour: c, character: 0, gear: [0; 3], team: 0, away: false, udp: None });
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
