//! Asks the home router to open the game port (UPnP IGD), so friends can
//! reach this PC without a port forward set up by hand.
//!
//! [`PortOpener::start`] works on a thread of its own (finding the router
//! takes up to a few seconds): it maps the port for TCP (lobby) and UDP
//! (game) to this PC, renews the mapping while it runs, and takes it away
//! again when the opener is dropped. Routers without UPnP (or with it off)
//! just answer nothing: [`PortOpener::state`] then says so, and the port
//! needs forwarding by hand as before.

use igd_next::{search_gateway, PortMappingProtocol, SearchOptions};
use std::net::{IpAddr, SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// What the router said.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RouterState {
    /// Still asking.
    Asking,
    /// The port is open; the router's internet address when it gave it.
    Open(Option<IpAddr>),
    /// Not opened (no UPnP router found, or it refused): why.
    Failed(String),
}

/// Keeps a router port mapping for as long as it lives.
pub struct PortOpener {
    state: Arc<Mutex<RouterState>>,
    stop: Arc<AtomicBool>,
}

/// How long a mapping is asked for (renewed well before it runs out).
const LEASE_SECS: u32 = 3600;
const RENEW: Duration = Duration::from_secs(20 * 60);
const DESCRIPTION: &str = "Shadow of Rome co-op";

impl PortOpener {
    /// Starts opening `port` (TCP and UDP) on the router.
    /// `SOR_UPNP=0` leaves the router alone (tests, or by choice).
    pub fn start(port: u16) -> PortOpener {
        let state = Arc::new(Mutex::new(RouterState::Asking));
        let stop = Arc::new(AtomicBool::new(false));
        if std::env::var("SOR_UPNP").as_deref() == Ok("0") {
            *state.lock().unwrap_or_else(|e| e.into_inner()) = RouterState::Failed("turned off (SOR_UPNP=0)".into());
            return PortOpener { state, stop };
        }
        let (st, sp) = (Arc::clone(&state), Arc::clone(&stop));
        let _ = std::thread::Builder::new().name("upnp".into()).spawn(move || run(port, &st, &sp));
        PortOpener { state, stop }
    }

    pub fn state(&self) -> RouterState {
        self.state.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

impl Drop for PortOpener {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

fn set(st: &Mutex<RouterState>, v: RouterState) {
    *st.lock().unwrap_or_else(|e| e.into_inner()) = v;
}

fn run(port: u16, st: &Mutex<RouterState>, stop: &AtomicBool) {
    let mut opts = SearchOptions::default();
    opts.timeout = Some(Duration::from_secs(3));
    let gw = match search_gateway(opts) {
        Ok(g) => g,
        Err(e) => return set(st, RouterState::Failed(format!("no router answered ({e})"))),
    };
    // This PC's address on the router's network: the one a packet to the
    // router leaves from.
    let local = UdpSocket::bind(("0.0.0.0", 0))
        .and_then(|s| s.connect(gw.addr).map(|_| s))
        .and_then(|s| s.local_addr())
        .map(|a| a.ip());
    let local = match local {
        Ok(ip) => SocketAddr::new(ip, port),
        Err(e) => return set(st, RouterState::Failed(format!("this PC's address: {e}"))),
    };
    let protos = [PortMappingProtocol::TCP, PortMappingProtocol::UDP];
    // Some routers only take a lease, some only a permanent mapping.
    let map = |lease: u32| -> Result<(), String> {
        for p in protos {
            gw.add_port(p, port, local, lease, DESCRIPTION).map_err(|e| format!("{p:?}: {e}"))?;
        }
        Ok(())
    };
    let lease = match map(LEASE_SECS) {
        Ok(()) => LEASE_SECS,
        Err(first) => match map(0) {
            Ok(()) => 0,
            Err(_) => return set(st, RouterState::Failed(format!("the router refused ({first})"))),
        },
    };
    set(st, RouterState::Open(gw.get_external_ip().ok()));
    let mut since = Instant::now();
    while !stop.load(Ordering::Relaxed) {
        std::thread::sleep(Duration::from_millis(200));
        if lease != 0 && since.elapsed() >= RENEW {
            since = Instant::now();
            let _ = map(lease);
        }
    }
    for p in protos {
        let _ = gw.remove_port(p, port);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turned_off_by_env() {
        std::env::set_var("SOR_UPNP", "0");
        let o = PortOpener::start(7777);
        assert!(matches!(o.state(), RouterState::Failed(_)));
        std::env::remove_var("SOR_UPNP");
    }
}
