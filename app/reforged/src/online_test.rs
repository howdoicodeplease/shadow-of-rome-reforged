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

use sor_platform::pad::PadInput;
use std::time::Instant;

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

    /// This side's scripted pad for the next tick: walks in a direction
    /// that changes now and then, sometimes attacks.
    pub fn pad(&mut self, mut p: PadInput) -> PadInput {
        self.ticks += 1;
        let seed = if self.host { 0x9e37_79b9u64 } else { 0x85eb_ca6bu64 };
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
