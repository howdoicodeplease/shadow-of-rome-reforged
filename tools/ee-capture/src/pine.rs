//! Client for PCSX2's PINE interface (IPC over TCP on Windows, port 28011
//! by default; enable it under Settings > Advanced > PINE, or let
//! `capture-inputs.ps1` turn it on for the run).
//!
//! Every packet is `u32 size` (including itself) followed by one or more
//! commands; the reply is `u32 size`, `u8 status` (0 ok, 0xff failed),
//! then each command's result in order. Memory reads and writes go
//! straight to EE RAM. A save state is taken on the emulator's CPU thread
//! after the reply, so the reply does not mean the file exists yet.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;

pub const DEFAULT_PORT: u16 = 28011;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cmd {
    Read32(u32),
    Read64(u32),
    Write32(u32, u32),
    Write64(u32, u64),
    SaveState(u8),
    LoadState(u8),
    /// Disc serial, e.g. `SLES-52950`.
    Id,
    /// 0 running, 1 paused, 2 shut down.
    Status,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reply {
    None,
    U32(u32),
    U64(u64),
    Text(String),
}

impl Reply {
    pub fn u32(&self) -> u32 {
        match self {
            Reply::U32(v) => *v,
            Reply::U64(v) => *v as u32,
            _ => 0,
        }
    }
    pub fn u64(&self) -> u64 {
        match self {
            Reply::U32(v) => u64::from(*v),
            Reply::U64(v) => *v,
            _ => 0,
        }
    }
}

/// Encode one command into a packet body.
fn encode(c: &Cmd, out: &mut Vec<u8>) {
    match *c {
        Cmd::Read32(a) => {
            out.push(2);
            out.extend_from_slice(&a.to_le_bytes());
        }
        Cmd::Read64(a) => {
            out.push(3);
            out.extend_from_slice(&a.to_le_bytes());
        }
        Cmd::Write32(a, v) => {
            out.push(6);
            out.extend_from_slice(&a.to_le_bytes());
            out.extend_from_slice(&v.to_le_bytes());
        }
        Cmd::Write64(a, v) => {
            out.push(7);
            out.extend_from_slice(&a.to_le_bytes());
            out.extend_from_slice(&v.to_le_bytes());
        }
        Cmd::SaveState(s) => out.extend_from_slice(&[9, s]),
        Cmd::LoadState(s) => out.extend_from_slice(&[0xA, s]),
        Cmd::Id => out.push(0xC),
        Cmd::Status => out.push(0xF),
    }
}

/// Commands per packet: well under PCSX2's 650,000-byte request and
/// 450,000-byte reply limits.
const MAX_BATCH: usize = 8192;

pub struct Pine<S> {
    s: S,
}

impl Pine<TcpStream> {
    pub fn connect(port: u16) -> Result<Pine<TcpStream>, String> {
        let s = TcpStream::connect(("127.0.0.1", port)).map_err(|e| {
            format!("PINE: cannot connect to 127.0.0.1:{port} ({e}); is PCSX2 running with PINE enabled?")
        })?;
        s.set_read_timeout(Some(Duration::from_secs(10)))
            .map_err(|e| e.to_string())?;
        s.set_nodelay(true).map_err(|e| e.to_string())?;
        Ok(Pine { s })
    }
}

impl<S: Read + Write> Pine<S> {
    pub fn new(s: S) -> Pine<S> {
        Pine { s }
    }

    /// Run commands in as few packets as possible; one reply per command.
    pub fn batch(&mut self, cmds: &[Cmd]) -> Result<Vec<Reply>, String> {
        let mut out = Vec::with_capacity(cmds.len());
        for chunk in cmds.chunks(MAX_BATCH) {
            out.extend(self.packet(chunk)?);
        }
        Ok(out)
    }

    fn packet(&mut self, cmds: &[Cmd]) -> Result<Vec<Reply>, String> {
        let mut body = Vec::new();
        for c in cmds {
            encode(c, &mut body);
        }
        let mut pkt = ((body.len() + 4) as u32).to_le_bytes().to_vec();
        pkt.extend_from_slice(&body);
        self.s
            .write_all(&pkt)
            .map_err(|e| format!("PINE write: {e}"))?;
        let mut head = [0u8; 4];
        self.s
            .read_exact(&mut head)
            .map_err(|e| format!("PINE read: {e}"))?;
        let size = u32::from_le_bytes(head) as usize;
        if !(5..=450_000).contains(&size) {
            return Err(format!("PINE: bad reply size {size}"));
        }
        let mut rest = vec![0u8; size - 4];
        self.s
            .read_exact(&mut rest)
            .map_err(|e| format!("PINE read: {e}"))?;
        if rest[0] != 0 {
            return Err(format!(
                "PINE: command failed (status {:#x}); is a game running?",
                rest[0]
            ));
        }
        let mut at = 1;
        let mut take = |n: usize| -> Result<&[u8], String> {
            let s = rest
                .get(at..at + n)
                .ok_or_else(|| "PINE: reply too short".to_string())?;
            at += n;
            Ok(s)
        };
        let mut replies = Vec::with_capacity(cmds.len());
        for c in cmds {
            replies.push(match c {
                Cmd::Read32(_) | Cmd::Status => {
                    Reply::U32(u32::from_le_bytes(take(4)?.try_into().expect("4")))
                }
                Cmd::Read64(_) => Reply::U64(u64::from_le_bytes(take(8)?.try_into().expect("8"))),
                Cmd::Id => {
                    let n = u32::from_le_bytes(take(4)?.try_into().expect("4")) as usize;
                    let t = take(n)?;
                    let t = t.split(|&b| b == 0).next().unwrap_or(&[]);
                    Reply::Text(String::from_utf8_lossy(t).into_owned())
                }
                _ => Reply::None,
            });
        }
        Ok(replies)
    }

    pub fn read32(&mut self, addr: u32) -> Result<u32, String> {
        Ok(self.batch(&[Cmd::Read32(addr)])?[0].u32())
    }

    pub fn write32(&mut self, addr: u32, v: u32) -> Result<(), String> {
        self.batch(&[Cmd::Write32(addr, v)]).map(|_| ())
    }

    /// `len` bytes from `addr` (8-aligned), by 64-bit reads.
    pub fn read_bytes(&mut self, addr: u32, len: u32) -> Result<Vec<u8>, String> {
        let cmds: Vec<Cmd> = (0..len.div_ceil(8))
            .map(|i| Cmd::Read64(addr + 8 * i))
            .collect();
        let r = self.batch(&cmds)?;
        let mut out: Vec<u8> = r.iter().flat_map(|x| x.u64().to_le_bytes()).collect();
        out.truncate(len as usize);
        Ok(out)
    }

    /// Write words at consecutive addresses.
    pub fn write_words(&mut self, addr: u32, words: &[u32]) -> Result<(), String> {
        let cmds: Vec<Cmd> = words
            .iter()
            .enumerate()
            .map(|(i, &w)| Cmd::Write32(addr + 4 * i as u32, w))
            .collect();
        self.batch(&cmds).map(|_| ())
    }

    pub fn game_id(&mut self) -> Result<String, String> {
        match self.batch(&[Cmd::Id])?.remove(0) {
            Reply::Text(t) => Ok(t),
            _ => Err("PINE: no game id".into()),
        }
    }

    pub fn status(&mut self) -> Result<u32, String> {
        Ok(self.batch(&[Cmd::Status])?[0].u32())
    }

    pub fn save_state(&mut self, slot: u8) -> Result<(), String> {
        self.batch(&[Cmd::SaveState(slot)]).map(|_| ())
    }

    pub fn load_state(&mut self, slot: u8) -> Result<(), String> {
        self.batch(&[Cmd::LoadState(slot)]).map(|_| ())
    }
}

/// An in-memory PINE server for tests: answers from a RAM image, the way
/// PCSX2 does.
pub mod fake {
    use std::io::{Read, Write};

    pub struct Server {
        pub ram: Vec<u8>,
        pub saved: Vec<u8>,
        pub loaded: Vec<u8>,
        pub id: String,
        /// Mailbox images to deliver, one per poll of an idle mailbox at
        /// `mailbox` (a stand-in for the game reaching a hook).
        pub hits: Vec<Vec<u8>>,
        /// Optional, one per hit: deliver it only while the word at
        /// `.0` is `.1` (the game reaches a site only while it is hooked).
        pub gates: Vec<Option<(u32, u32)>>,
        pub mailbox: u32,
        input: Vec<u8>,
        output: Vec<u8>,
    }

    impl Server {
        pub fn new(ram: Vec<u8>) -> Server {
            Server {
                ram,
                saved: Vec::new(),
                loaded: Vec::new(),
                id: "SLES-52950".into(),
                hits: Vec::new(),
                gates: Vec::new(),
                mailbox: 0,
                input: Vec::new(),
                output: Vec::new(),
            }
        }

        fn rd(&self, a: u32, n: usize) -> u64 {
            let a = (a & 0x01FF_FFFF) as usize;
            let mut b = [0u8; 8];
            b[..n].copy_from_slice(&self.ram[a..a + n]);
            u64::from_le_bytes(b)
        }

        fn wr(&mut self, a: u32, v: u64, n: usize) {
            let a = (a & 0x01FF_FFFF) as usize;
            self.ram[a..a + n].copy_from_slice(&v.to_le_bytes()[..n]);
        }

        fn serve(&mut self) {
            while self.input.len() >= 4 {
                let size = u32::from_le_bytes(self.input[..4].try_into().unwrap()) as usize;
                if self.input.len() < size {
                    return;
                }
                let pkt: Vec<u8> = self.input.drain(..size).skip(4).collect();
                let mut r = vec![0u8; 5];
                let mut i = 0;
                let u32_at =
                    |p: &[u8], i: usize| u32::from_le_bytes(p[i..i + 4].try_into().unwrap());
                while i < pkt.len() {
                    let op = pkt[i];
                    i += 1;
                    match op {
                        2 | 3 => {
                            let n = if op == 2 { 4 } else { 8 };
                            let a = u32_at(&pkt, i);
                            if op == 2
                                && a == self.mailbox
                                && self.rd(a, 4) == 0
                                && !self.hits.is_empty()
                                && self
                                    .gates
                                    .first()
                                    .copied()
                                    .flatten()
                                    .map_or(true, |(ga, gw)| self.rd(ga, 4) == u64::from(gw))
                            {
                                let img = self.hits.remove(0);
                                if !self.gates.is_empty() {
                                    self.gates.remove(0);
                                }
                                let at = (a & 0x01FF_FFFF) as usize;
                                self.ram[at..at + img.len()].copy_from_slice(&img);
                            }
                            let v = self.rd(u32_at(&pkt, i), n);
                            r.extend_from_slice(&v.to_le_bytes()[..n]);
                            i += 4;
                        }
                        6 => {
                            let (a, v) = (u32_at(&pkt, i), u32_at(&pkt, i + 4));
                            self.wr(a, u64::from(v), 4);
                            i += 8;
                        }
                        7 => {
                            let a = u32_at(&pkt, i);
                            let v = u64::from_le_bytes(pkt[i + 4..i + 12].try_into().unwrap());
                            self.wr(a, v, 8);
                            i += 12;
                        }
                        9 => {
                            self.saved.push(pkt[i]);
                            i += 1;
                        }
                        0xA => {
                            self.loaded.push(pkt[i]);
                            i += 1;
                        }
                        0xC => {
                            let t = format!("{}\0", self.id);
                            r.extend_from_slice(&(t.len() as u32).to_le_bytes());
                            r.extend_from_slice(t.as_bytes());
                        }
                        0xF => r.extend_from_slice(&0u32.to_le_bytes()),
                        _ => {
                            r = vec![0, 0, 0, 0, 0xff];
                            break;
                        }
                    }
                }
                let n = r.len() as u32;
                r[..4].copy_from_slice(&n.to_le_bytes());
                self.output.extend_from_slice(&r);
            }
        }
    }

    impl Read for Server {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            let n = buf.len().min(self.output.len());
            buf[..n].copy_from_slice(&self.output[..n]);
            self.output.drain(..n);
            Ok(n)
        }
    }

    impl Write for Server {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.input.extend_from_slice(buf);
            self.serve();
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn batch_round_trip_against_fake_server() {
        let mut p = Pine::new(fake::Server::new(vec![0; 32 << 20]));
        p.write_words(0x100, &[1, 2, 3]).unwrap();
        assert_eq!(p.read32(0x104).unwrap(), 2);
        assert_eq!(
            p.read_bytes(0x100, 12).unwrap(),
            [1, 0, 0, 0, 2, 0, 0, 0, 3, 0, 0, 0]
        );
        p.batch(&[Cmd::Write64(0x200, 0x1122_3344_5566_7788)])
            .unwrap();
        assert_eq!(p.read32(0x204).unwrap(), 0x1122_3344);
        assert_eq!(p.game_id().unwrap(), "SLES-52950");
        assert_eq!(p.status().unwrap(), 0);
        // Big batches are split.
        let cmds: Vec<Cmd> = (0..20_000).map(|i| Cmd::Read32(4 * i)).collect();
        assert_eq!(p.batch(&cmds).unwrap().len(), 20_000);
    }
}
