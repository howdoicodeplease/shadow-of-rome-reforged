//! Playing through a relay instead of straight over the internet: Steam's
//! (when Steam runs; Valve's free test app 480, "Spacewar"), so two PCs
//! behind routers that let nothing in still reach each other.
//!
//! A [`Relay`] carries datagrams between player ids on two channels:
//! [`LOBBY`] (reliable, in order: the lobby's [`Msg`]s, cut into pieces
//! the relay takes) and [`GAME`] (unreliable: GGRS's packets). [`Hub`]
//! sorts what arrives by sender; [`RelayLink`] is a lobby [`Link`] over
//! it and [`MixSocket`] the game socket that sends to IP addresses over
//! UDP and to relay ids over the relay.
//!
//! Besides Steam there is a stand-in over local TCP (`SOR_FAKE_RELAY=ID`,
//! ids are ports 40000+ID on this PC) so the whole path is tested without
//! Steam.

use crate::lobby::{Link, Msg, MAX_MSG};
use ggrs::{Message, NonBlockingSocket};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Where a player is reached: an IP address (UDP/TCP) or a relay id.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Serialize, Deserialize)]
pub enum PeerAddr {
    Ip(SocketAddr),
    Relay(u64),
}

impl std::fmt::Display for PeerAddr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PeerAddr::Ip(a) => write!(f, "{a}"),
            PeerAddr::Relay(id) => write!(f, "steam:{id}"),
        }
    }
}

pub const LOBBY: u32 = 0;
pub const GAME: u32 = 1;

/// Datagrams between player ids.
pub trait Relay: Send + Sync {
    /// This PC's id.
    fn me(&self) -> u64;
    /// What the relay is called to players ("Steam").
    fn kind(&self) -> &'static str;
    /// A player's name, when the relay knows it.
    fn name_of(&self, _id: u64) -> Option<String> {
        None
    }
    /// The id of a friend called `name` (Steam friends list).
    fn find(&self, _name: &str) -> Option<u64> {
        None
    }
    /// Biggest datagram [`Relay::send`] takes.
    fn max_size(&self) -> usize;
    fn send(&self, to: u64, channel: u32, reliable: bool, data: &[u8]) -> Result<(), String>;
    /// Everything that arrived on `channel` since the last call.
    fn recv(&self, channel: u32) -> Vec<(u64, Vec<u8>)>;
    /// Players the relay lost touch with since the last call.
    fn failed(&self) -> Vec<u64> {
        Vec::new()
    }
}

/// Sorts a relay's arrivals by sender.
pub struct Hub {
    pub relay: Box<dyn Relay>,
    st: Mutex<HubState>,
}

#[derive(Default)]
struct HubState {
    lobby: HashMap<u64, VecDeque<Vec<u8>>>,
    game: VecDeque<(u64, Vec<u8>)>,
    /// Senders heard from that no link has claimed yet (a host's new
    /// players).
    unclaimed: Vec<u64>,
    claimed: HashSet<u64>,
    failed: HashSet<u64>,
}

impl Hub {
    pub fn new(relay: Box<dyn Relay>) -> Arc<Hub> {
        Arc::new(Hub { relay, st: Mutex::new(HubState::default()) })
    }

    fn st(&self) -> std::sync::MutexGuard<'_, HubState> {
        self.st.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Takes in what arrived.
    pub fn pump(&self) {
        let lobby = self.relay.recv(LOBBY);
        let game = self.relay.recv(GAME);
        let failed = self.relay.failed();
        let mut st = self.st();
        for (from, d) in lobby {
            if !st.claimed.contains(&from) && !st.unclaimed.contains(&from) {
                st.unclaimed.push(from);
            }
            st.lobby.entry(from).or_default().push_back(d);
        }
        st.game.extend(game);
        st.failed.extend(failed);
    }

    /// Host: players who have started talking (each once).
    pub fn newcomers(self: &Arc<Self>) -> Vec<RelayLink> {
        self.pump();
        let ids = std::mem::take(&mut self.st().unclaimed);
        ids.into_iter().map(|id| RelayLink::new(Arc::clone(self), id)).collect()
    }
}

/// Pieces of a lobby message: first byte 1 = more follow, 0 = the last.
const MORE: u8 = 1;
const LAST: u8 = 0;

/// A [`Link`] to one player through a [`Hub`].
pub struct RelayLink {
    hub: Arc<Hub>,
    peer: u64,
    partial: Vec<u8>,
}

impl RelayLink {
    pub fn new(hub: Arc<Hub>, peer: u64) -> RelayLink {
        {
            let mut st = hub.st();
            st.claimed.insert(peer);
            st.unclaimed.retain(|&p| p != peer);
            st.failed.remove(&peer);
        }
        RelayLink { hub, peer, partial: Vec::new() }
    }

    pub fn peer_id(&self) -> u64 {
        self.peer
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

impl Drop for RelayLink {
    fn drop(&mut self) {
        let mut st = self.hub.st();
        st.claimed.remove(&self.peer);
        st.lobby.remove(&self.peer);
    }
}

impl Link for RelayLink {
    fn send(&mut self, m: &Msg) -> Result<(), String> {
        let body = bincode::serialize(m).map_err(|e| e.to_string())?;
        let step = self.hub.relay.max_size().saturating_sub(1).max(1);
        let mut pieces = body.chunks(step).peekable();
        if pieces.peek().is_none() {
            return self.hub.relay.send(self.peer, LOBBY, true, &[LAST]);
        }
        while let Some(p) = pieces.next() {
            let mut d = Vec::with_capacity(p.len() + 1);
            d.push(if pieces.peek().is_some() { MORE } else { LAST });
            d.extend_from_slice(p);
            self.hub.relay.send(self.peer, LOBBY, true, &d)?;
        }
        Ok(())
    }

    fn poll(&mut self) -> Result<Option<Msg>, String> {
        self.hub.pump();
        let mut st = self.hub.st();
        if st.failed.contains(&self.peer) {
            return Err("connection closed".into());
        }
        let q = st.lobby.entry(self.peer).or_default();
        while let Some(d) = q.pop_front() {
            let (&flag, rest) = d.split_first().ok_or("empty piece")?;
            self.partial.extend_from_slice(rest);
            if self.partial.len() > MAX_MSG {
                return Err("message too big".into());
            }
            if flag == LAST {
                let whole = std::mem::take(&mut self.partial);
                let m = bincode::deserialize(&whole).map_err(|e| format!("bad message: {e}"))?;
                return Ok(Some(m));
            }
        }
        Ok(None)
    }

    fn peer(&self) -> Option<PeerAddr> {
        Some(PeerAddr::Relay(self.peer))
    }
}

/// The game's socket: UDP for IP addresses, the relay for relay ids.
pub struct MixSocket<U> {
    pub udp: U,
    pub hub: Option<Arc<Hub>>,
}

impl<U> NonBlockingSocket<PeerAddr> for MixSocket<U>
where
    U: NonBlockingSocket<SocketAddr>,
{
    fn send_to(&mut self, msg: &Message, addr: &PeerAddr) {
        match addr {
            PeerAddr::Ip(a) => self.udp.send_to(msg, a),
            PeerAddr::Relay(id) => {
                if let (Some(h), Ok(b)) = (&self.hub, bincode::serialize(msg)) {
                    let _ = h.relay.send(*id, GAME, false, &b);
                }
            }
        }
    }

    fn receive_all_messages(&mut self) -> Vec<(PeerAddr, Message)> {
        let mut out: Vec<(PeerAddr, Message)> = self.udp.receive_all_messages().into_iter().map(|(a, m)| (PeerAddr::Ip(a), m)).collect();
        if let Some(h) = &self.hub {
            h.pump();
            let got: Vec<_> = h.st().game.drain(..).collect();
            for (from, d) in got {
                if let Ok(m) = bincode::deserialize(&d) {
                    out.push((PeerAddr::Relay(from), m));
                }
            }
        }
        out
    }
}

/// Stand-in relay over local TCP (reliable and in order, like Steam's
/// reliable messages): id N listens on port 40000+N. Each frame: channel
/// u8, sender id u64, length u32, data.
pub struct UdpRelay {
    me: u64,
    listener: std::net::TcpListener,
    st: Mutex<FakeState>,
}

#[derive(Default)]
struct FakeState {
    out: HashMap<u64, std::net::TcpStream>,
    inc: Vec<(std::net::TcpStream, Vec<u8>)>,
    queued: HashMap<u32, Vec<(u64, Vec<u8>)>>,
}

impl UdpRelay {
    pub const BASE: u16 = 40000;

    pub fn new(me: u64) -> Result<UdpRelay, String> {
        let listener = std::net::TcpListener::bind(("127.0.0.1", Self::BASE + me as u16)).map_err(|e| format!("fake relay {me}: {e}"))?;
        listener.set_nonblocking(true).map_err(|e| e.to_string())?;
        Ok(UdpRelay { me, listener, st: Mutex::new(FakeState::default()) })
    }

    /// `SOR_FAKE_RELAY=ID` (tests): this PC's stand-in relay.
    pub fn from_env() -> Option<UdpRelay> {
        let id = std::env::var("SOR_FAKE_RELAY").ok()?.parse().ok()?;
        UdpRelay::new(id).ok()
    }
}

impl Relay for UdpRelay {
    fn me(&self) -> u64 {
        self.me
    }
    fn kind(&self) -> &'static str {
        "Test"
    }
    fn find(&self, name: &str) -> Option<u64> {
        name.parse().ok()
    }
    fn max_size(&self) -> usize {
        60_000
    }
    fn send(&self, to: u64, channel: u32, _reliable: bool, data: &[u8]) -> Result<(), String> {
        use std::io::Write;
        let mut st = self.st.lock().unwrap_or_else(|e| e.into_inner());
        if !st.out.contains_key(&to) {
            let s = std::net::TcpStream::connect(("127.0.0.1", Self::BASE + to as u16)).map_err(|e| format!("relay {to}: {e}"))?;
            let _ = s.set_nodelay(true);
            st.out.insert(to, s);
        }
        let mut d = Vec::with_capacity(data.len() + 13);
        d.push(channel as u8);
        d.extend_from_slice(&self.me.to_le_bytes());
        d.extend_from_slice(&(data.len() as u32).to_le_bytes());
        d.extend_from_slice(data);
        let s = st.out.get_mut(&to).expect("inserted");
        if let Err(e) = s.write_all(&d) {
            st.out.remove(&to);
            return Err(e.to_string());
        }
        Ok(())
    }
    fn recv(&self, channel: u32) -> Vec<(u64, Vec<u8>)> {
        use std::io::Read;
        let mut st = self.st.lock().unwrap_or_else(|e| e.into_inner());
        while let Ok((s, _)) = self.listener.accept() {
            let _ = s.set_nonblocking(true);
            st.inc.push((s, Vec::new()));
        }
        let mut got = Vec::new();
        for (s, buf) in st.inc.iter_mut() {
            let mut tmp = [0u8; 65536];
            while let Ok(n) = s.read(&mut tmp) {
                if n == 0 {
                    break;
                }
                buf.extend_from_slice(&tmp[..n]);
            }
            while buf.len() >= 13 {
                let n = u32::from_le_bytes(buf[9..13].try_into().expect("4 bytes")) as usize;
                if buf.len() < 13 + n {
                    break;
                }
                let ch = buf[0] as u32;
                let from = u64::from_le_bytes(buf[1..9].try_into().expect("8 bytes"));
                got.push((ch, from, buf[13..13 + n].to_vec()));
                buf.drain(..13 + n);
            }
        }
        for (ch, from, d) in got {
            st.queued.entry(ch).or_default().push((from, d));
        }
        st.queued.remove(&channel).unwrap_or_default()
    }
}

/// Steam's relay (SteamNetworkingMessages), under Valve's test app 480.
#[cfg(feature = "steam")]
pub mod steam {
    use super::Relay;
    use steamworks::networking_types::{NetworkingIdentity, SendFlags};
    use steamworks::{Client, FriendFlags, SteamId};
    use std::sync::{Arc, Mutex};

    pub struct SteamRelay {
        client: Client,
        failed: Arc<Mutex<Vec<u64>>>,
    }

    /// Valve's free test app ("Spacewar"): the game has no app id of its
    /// own, so Steam shows the player as in Spacewar while this runs.
    pub const APP: u32 = 480;

    impl SteamRelay {
        /// Starts Steam's side (Steam must be running and signed in).
        pub fn start() -> Result<SteamRelay, String> {
            // The exe loads steam_api64.dll on first use (delay-loaded):
            // without it, any Steam call would end the game.
            #[cfg(windows)]
            {
                let dll = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.join("steam_api64.dll")));
                if !dll.is_some_and(|d| d.exists()) {
                    return Err("steam_api64.dll is not next to the game (only Steam's relay needs it: joining by IP address still works)".into());
                }
            }
            let client = Client::init_app(APP).map_err(|e| format!("Steam is not running ({e})"))?;
            let msgs = client.networking_messages();
            msgs.session_request_callback(|req| {
                req.accept();
            });
            let failed = Arc::new(Mutex::new(Vec::new()));
            let f = Arc::clone(&failed);
            msgs.session_failed_callback(move |info| {
                if let Some(id) = info.identity_remote().and_then(|i| i.steam_id()) {
                    f.lock().unwrap_or_else(|e| e.into_inner()).push(id.raw());
                }
            });
            client.networking_utils().init_relay_network_access();
            Ok(SteamRelay { client, failed })
        }
    }

    impl Relay for SteamRelay {
        fn me(&self) -> u64 {
            self.client.user().steam_id().raw()
        }
        fn kind(&self) -> &'static str {
            "Steam"
        }
        fn name_of(&self, id: u64) -> Option<String> {
            Some(self.client.friends().get_friend(SteamId::from_raw(id)).name())
        }
        fn find(&self, name: &str) -> Option<u64> {
            let want = name.trim().to_lowercase();
            if let Ok(id) = want.parse::<u64>() {
                return Some(id);
            }
            self.client
                .friends()
                .get_friends(FriendFlags::IMMEDIATE)
                .into_iter()
                .find(|f| f.name().to_lowercase() == want)
                .map(|f| f.id().raw())
        }
        fn max_size(&self) -> usize {
            256 * 1024
        }
        fn send(&self, to: u64, channel: u32, reliable: bool, data: &[u8]) -> Result<(), String> {
            let who = NetworkingIdentity::new_steam_id(SteamId::from_raw(to));
            let flags = if reliable { SendFlags::RELIABLE | SendFlags::AUTO_RESTART_BROKEN_SESSION } else { SendFlags::UNRELIABLE_NO_DELAY | SendFlags::AUTO_RESTART_BROKEN_SESSION };
            self.client.networking_messages().send_message_to_user(who, flags, data, channel).map_err(|e| e.to_string())
        }
        fn recv(&self, channel: u32) -> Vec<(u64, Vec<u8>)> {
            self.client.run_callbacks();
            self.client
                .networking_messages()
                .receive_messages_on_channel(channel, 256)
                .into_iter()
                .filter_map(|m| Some((m.identity_peer().steam_id()?.raw(), m.data().to_vec())))
                .collect()
        }
        fn failed(&self) -> Vec<u64> {
            std::mem::take(&mut *self.failed.lock().unwrap_or_else(|e| e.into_inner()))
        }
    }
}

/// The relay this PC can use now, if any: the test stand-in when asked
/// for, else Steam (built with Steam, and Steam running).
pub fn start() -> Result<Arc<Hub>, String> {
    if let Some(r) = UdpRelay::from_env() {
        return Ok(Hub::new(Box::new(r)));
    }
    #[cfg(feature = "steam")]
    {
        return steam::SteamRelay::start().map(|r| Hub::new(Box::new(r)));
    }
    #[allow(unreachable_code)]
    Err("this build has no Steam support".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn big_message_in_pieces() {
        let a = Hub::new(Box::new(UdpRelay::new(901).unwrap()));
        let b = Hub::new(Box::new(UdpRelay::new(902).unwrap()));
        let mut la = RelayLink::new(Arc::clone(&a), 902);
        // 300 KB: five pieces of the stand-in's 60 KB.
        let big: Vec<u8> = (0..300_000u32).map(|i| (i * 7) as u8).collect();
        la.send(&Msg::Chat { from: "a".into(), text: "hi".into() }).unwrap();
        la.send(&Msg::Have { hashes: big.chunks(8).map(|c| c.iter().map(|&x| x as u64).sum()).collect() }).unwrap();
        // B has not met A yet: A shows up as a newcomer.
        let end = Instant::now() + Duration::from_secs(5);
        let mut lb = loop {
            if let Some(l) = b.newcomers().pop() {
                break l;
            }
            assert!(Instant::now() < end, "no newcomer");
            std::thread::sleep(Duration::from_millis(2));
        };
        assert_eq!(lb.peer(), Some(PeerAddr::Relay(901)));
        assert!(matches!(lb.wait(Duration::from_secs(5)).unwrap(), Msg::Chat { .. }));
        match lb.wait(Duration::from_secs(5)).unwrap() {
            Msg::Have { hashes } => assert_eq!(hashes.len(), 37_500),
            m => panic!("{m:?}"),
        }
    }
}
