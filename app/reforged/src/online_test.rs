//! A timed online co-op check with no player (`SOR_ONLINE_TEST`), for two
//! game windows on one PC:
//!
//! - `host,SNAPSHOT,SECONDS[,PORT]`: after 10 s loads SNAPSHOT and hosts.
//! - `join,ADDRESS,SECONDS[,PORT[,SNAPSHOT]]`: after 20 s joins ADDRESS
//!   (with SNAPSHOT: loads it at 10 s first, as this PC's own game).
//!
//! Both then press scripted buttons (different per side, so the game has
//! to go back for late input), print the session's numbers every 5 s
//! ("online test: ..."), and quit SECONDS after the game started. Changes
//! no save or setting file.
//!
//! `SOR_ONLINE_TEST_PLAYERS=N` (host, also `--play-test`'s `friend
//! online`): begins once N players sit in the lobby (2 unless given).
//! `SOR_ONLINE_TEST_NAME`: this side's name. `SOR_ONLINE_TEST_BLIND=1`:
//! the shared game is not drawn (many copies on one PC, at full speed).
//! `SOR_ONLINE_TEST_QUIT=S`: S seconds into the game, a side that hosts
//! by then (also one that took over) pauses and picks Quit, and begins
//! again from the lobby.

use sor_platform::pad::PadInput;
use std::time::Instant;

/// Players the host waits for before it begins (tests).
pub fn players_wanted() -> usize {
    std::env::var("SOR_ONLINE_TEST_PLAYERS").ok().and_then(|v| v.parse().ok()).unwrap_or(2).clamp(2, crate::online::SEATS)
}

/// The shared game is played but not drawn (tests).
pub fn blind() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("SOR_ONLINE_TEST_BLIND").is_some())
}

pub struct OnlineTest {
    pub host: bool,
    pub target: String,
    pub seconds: f64,
    pub port: Option<u16>,
    pub phase: u8,
    pub since: Instant,
    pub last_print: Instant,
    pub ticks: u64,
    /// Ticks the pick card has been up.
    pub ticks_card: u64,
    /// Join: a snapshot this side loads first (its own game; at 10 s).
    pub own: Option<String>,
    /// `SOR_ONLINE_TEST_QUIT`.
    quit: Option<f64>,
}

impl OnlineTest {
    pub fn from_env() -> Option<OnlineTest> {
        let v = std::env::var("SOR_ONLINE_TEST").ok()?;
        let parts: Vec<&str> = v.split(',').map(str::trim).collect();
        let host = match parts.first().copied() {
            Some("host") => true,
            Some("join") => false,
            _ => {
                eprintln!("online test: SOR_ONLINE_TEST=host,SNAPSHOT,SECONDS or join,ADDRESS,SECONDS");
                return None;
            }
        };
        Some(OnlineTest {
            host,
            target: parts.get(1).unwrap_or(&"").to_string(),
            seconds: parts.get(2).and_then(|s| s.parse().ok()).unwrap_or(60.0),
            port: parts.get(3).and_then(|s| s.parse().ok()),
            phase: 0,
            since: Instant::now(),
            last_print: Instant::now(),
            ticks: 0,
            ticks_card: 0,
            own: parts.get(4).filter(|s| !s.is_empty()).map(|s| s.to_string()),
            quit: std::env::var("SOR_ONLINE_TEST_QUIT").ok().and_then(|v| v.parse().ok()),
        })
    }

    /// This side's buttons on Gladiator's Trial's pick card: a different
    /// card on each side, now and then the reroll first.
    pub fn card(&self) -> u16 {
        use crate::input::btn;
        let t = self.ticks_card;
        let step = if self.host { 11 } else { 17 };
        if t % step >= 3 {
            return 0;
        }
        match (t / step, self.host) {
            (0, _) => 0,
            (1, false) => btn::DOWN,
            (2, false) => btn::CROSS,
            (3, false) | (1, true) => btn::RIGHT,
            (2, true) => btn::RIGHT,
            _ => btn::CROSS,
        }
    }

    /// The host's way out of the game: pause, up to the last row (Quit),
    /// yes. `None`: not now.
    pub fn quit_pad(&self) -> Option<u16> {
        use crate::input::btn;
        let t = self.since.elapsed().as_secs_f64() - self.quit?;
        if self.phase != 2 || !(0.0..8.0).contains(&t) {
            return None;
        }
        let taps = [(0.5, 0.4, btn::START), (2.5, 0.1, btn::UP), (3.5, 0.1, btn::CROSS), (5.0, 0.1, btn::DOWN), (6.0, 0.1, btn::CROSS)];
        Some(taps.iter().find(|&&(at, held, _)| (at..at + held).contains(&t)).map_or(0, |&(_, _, b)| b))
    }

    /// `SOR_ONLINE_TEST_QUIT` is done: the title comes up.
    pub fn past_quit(&self) -> bool {
        self.phase == 2 && self.quit.is_some_and(|q| self.since.elapsed().as_secs_f64() > q + 8.0)
    }

    /// This side's scripted pad for the next tick: walks in a direction
    /// that changes now and then, sometimes attacks.
    pub fn pad(&mut self, mut p: PadInput) -> PadInput {
        self.ticks += 1;
        // (Each friend has a port of their own on one PC.)
        let seed = if self.host { 0x9e37_79b9u64 } else { 0x85eb_ca6bu64 + u64::from(self.port.unwrap_or(0)) };
        let span = if self.host { 37 } else { 53 };
        let k = self.ticks / span;
        let r = (k.wrapping_add(seed)).wrapping_mul(0x2545_f491_4f6c_dd1d);
        let dir = (r >> 33) % 9;
        let (x, y) = [(0x80, 0x80), (0x00, 0x80), (0xff, 0x80), (0x80, 0x00), (0x80, 0xff), (0x20, 0x20), (0xe0, 0x20), (0x20, 0xe0), (0xe0, 0xe0)][dir as usize];
        p.connected = true;
        p.sticks[2] = x;
        p.sticks[3] = y;
        // Square (attack) a few ticks out of every 23 on the host, 31 on
        // the friend.
        let every = if self.host { 23 } else { 31 };
        p.buttons = if self.ticks % every < 3 { 0x0080 } else { 0 };
        p
    }
}
