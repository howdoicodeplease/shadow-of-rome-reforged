//! Memory cards: `libmc` (`sceMc*`).
//!
//! Each card is a small in-memory file system. Saves are *data*: the engine
//! persists a card with [`Card`]'s [`Snapshot`] bytes (or exports single
//! files) wherever the player keeps saves. Every `sceMc*` command finishes
//! when it is issued; `sceMcSync` then hands back the command number and its
//! result, as the library does once the IOP has answered.

use std::collections::BTreeMap;

use crate::mem::{read_cstr, write_cstr, GuestMem};
use crate::snapshot::{Reader, SnapError, Snapshot, Writer};

/// `sceMcFunc*` command numbers, as `sceMcSync` reports them.
pub const FUNC_GET_INFO: i32 = 0x01;
pub const FUNC_OPEN: i32 = 0x02;
pub const FUNC_CLOSE: i32 = 0x03;
pub const FUNC_SEEK: i32 = 0x04;
pub const FUNC_READ: i32 = 0x05;
pub const FUNC_WRITE: i32 = 0x06;
pub const FUNC_MKDIR: i32 = 0x0b;
pub const FUNC_CHDIR: i32 = 0x0c;
pub const FUNC_GET_DIR: i32 = 0x0d;
pub const FUNC_FORMAT: i32 = 0x10;

/// `sceMcSync` results.
pub const SYNC_DONE: i32 = 1;
pub const SYNC_NONE: i32 = -1;

/// Command results.
pub const RES_OK: i32 = 0;
/// GetInfo: a card that was not seen before (inserted / swapped).
pub const RES_NEW_CARD: i32 = -1;
pub const RES_NO_CARD: i32 = -10;
pub const RES_UNFORMATTED: i32 = -2;
pub const RES_NO_ENTRY: i32 = -4;
pub const RES_EXISTS: i32 = -4;
pub const RES_BAD_FD: i32 = -5;
pub const RES_FULL: i32 = -8;

/// `sceMcGetInfo` type for a PS2 memory card.
pub const TYPE_PS2: i32 = 2;
/// Clusters (1 KB) free on an empty formatted 8 MB card.
pub const FREE_EMPTY: i32 = 8000;

/// Open flags.
pub const O_WRONLY: u32 = 0x2;
pub const O_RDWR: u32 = 0x3;
pub const O_CREAT: u32 = 0x200;

/// Attributes `sceMcGetDir` reports.
pub const ATTR_DIR: u16 = 0x8427;
pub const ATTR_FILE: u16 = 0x8497;

/// The fixed date stamped on entries (the port has no clock in the sim):
/// 2005-01-01 00:00:00, in `sceMcStDateTime` layout.
pub const FIXED_DATE: [u8; 8] = [0, 0, 0, 0, 1, 1, 0xd5, 0x07];

/// One file or directory, by absolute path (`/BESLES-52950/DATA`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    pub is_dir: bool,
    pub data: Vec<u8>,
}

/// One memory card's contents.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Card {
    pub formatted: bool,
    pub nodes: BTreeMap<String, Node>,
}

impl Card {
    pub fn formatted() -> Self {
        Card {
            formatted: true,
            nodes: BTreeMap::new(),
        }
    }

    /// Clusters still free.
    pub fn free_clusters(&self) -> i32 {
        let used: usize = self
            .nodes
            .values()
            .map(|n| {
                if n.is_dir {
                    1
                } else {
                    n.data.len().div_ceil(1024).max(1)
                }
            })
            .sum();
        FREE_EMPTY - used as i32
    }
}

impl Snapshot for Card {
    fn save(&self, w: &mut Writer) {
        w.section(u32::from_le_bytes(*b"MCD1"));
        w.bool(self.formatted);
        w.len(self.nodes.len());
        for (p, n) in &self.nodes {
            w.bytes(p.as_bytes());
            w.bool(n.is_dir);
            w.bytes(&n.data);
        }
    }
    fn load(r: &mut Reader<'_>) -> Result<Self, SnapError> {
        r.section(u32::from_le_bytes(*b"MCD1"))?;
        let formatted = r.bool()?;
        let mut nodes = BTreeMap::new();
        for _ in 0..r.len(1 << 16)? {
            let p = String::from_utf8(r.bytes()?).map_err(|_| SnapError::Invalid("path"))?;
            let is_dir = r.bool()?;
            nodes.insert(
                p,
                Node {
                    is_dir,
                    data: r.bytes()?,
                },
            );
        }
        Ok(Card { formatted, nodes })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McFile {
    pub port: usize,
    pub path: String,
    pub pos: u32,
    pub flags: u32,
}

/// Both slots and the library's state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemoryCards {
    /// Port 0 and port 1 (slot 0 only, as on a console without a multitap).
    pub cards: [Option<Card>; 2],
    /// Whether `sceMcGetInfo` has reported the current card once.
    seen: [bool; 2],
    cwd: [String; 2],
    pub files: BTreeMap<i32, McFile>,
    next_fd: i32,
    /// Finished command waiting for `sceMcSync`.
    pending: Option<(i32, i32)>,
    /// Cards written since the last [`MemoryCards::take_dirty`].
    dirty: [bool; 2],
}

impl Default for MemoryCards {
    fn default() -> Self {
        MemoryCards {
            cards: [None, None],
            seen: [false; 2],
            cwd: [String::from("/"), String::from("/")],
            files: BTreeMap::new(),
            next_fd: 0,
            pending: None,
            dirty: [false; 2],
        }
    }
}

fn join(cwd: &str, name: &str) -> String {
    let raw = if name.starts_with('/') {
        name.to_string()
    } else {
        format!("{}/{}", cwd.trim_end_matches('/'), name)
    };
    let mut parts: Vec<&str> = Vec::new();
    for p in raw.split('/') {
        match p {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            p => parts.push(p),
        }
    }
    format!("/{}", parts.join("/"))
}

fn parent(path: &str) -> &str {
    match path.rfind('/') {
        Some(0) | None => "/",
        Some(p) => &path[..p],
    }
}

/// `*` and `?` matching, as the card's directory listing does.
pub fn wildcard(pat: &[u8], name: &[u8]) -> bool {
    match (pat.first(), name.first()) {
        (None, None) => true,
        (Some(b'*'), _) => {
            wildcard(&pat[1..], name) || (!name.is_empty() && wildcard(pat, &name[1..]))
        }
        (Some(b'?'), Some(_)) => wildcard(&pat[1..], &name[1..]),
        (Some(a), Some(b)) if a == b => wildcard(&pat[1..], &name[1..]),
        _ => false,
    }
}

impl MemoryCards {
    pub fn new() -> Self {
        Self::default()
    }

    /// Inserts (or replaces) the card in `port`; the next `sceMcGetInfo`
    /// reports a new card.
    pub fn insert(&mut self, port: usize, card: Option<Card>) {
        if port < 2 {
            self.cards[port] = card;
            self.seen[port] = false;
            self.files.retain(|_, f| f.port != port);
        }
    }

    /// Ports whose card changed since the last call (to persist them).
    pub fn take_dirty(&mut self) -> Vec<usize> {
        let out = (0..2).filter(|&p| self.dirty[p]).collect();
        self.dirty = [false; 2];
        out
    }

    fn finish(&mut self, func: i32, result: i32) -> i32 {
        self.pending = Some((func, result));
        0
    }

    fn card(&mut self, port: i32) -> Result<&mut Card, i32> {
        let p = usize::try_from(port)
            .ok()
            .filter(|&p| p < 2)
            .ok_or(RES_NO_CARD)?;
        match self.cards[p].as_mut() {
            Some(c) if c.formatted => Ok(c),
            Some(_) => Err(RES_UNFORMATTED),
            None => Err(RES_NO_CARD),
        }
    }

    /// `sceMcInit()`.
    pub fn init(&mut self) -> i32 {
        0
    }

    /// `sceMcGetInfo(port, slot, type*, free*, format*)`.
    pub fn get_info(
        &mut self,
        m: &mut dyn GuestMem,
        port: i32,
        _slot: i32,
        ty: u32,
        free: u32,
        format: u32,
    ) -> i32 {
        let p = (port & 1) as usize;
        let res = match self.cards[p].as_ref() {
            None => {
                if ty != 0 {
                    m.write_u32(ty, 0);
                }
                RES_NO_CARD
            }
            Some(c) => {
                if ty != 0 {
                    m.write_u32(ty, TYPE_PS2 as u32);
                }
                if free != 0 {
                    m.write_u32(
                        free,
                        if c.formatted {
                            c.free_clusters() as u32
                        } else {
                            0
                        },
                    );
                }
                if format != 0 {
                    m.write_u32(format, c.formatted as u32);
                }
                if self.seen[p] {
                    RES_OK
                } else {
                    self.seen[p] = true;
                    RES_NEW_CARD
                }
            }
        };
        self.finish(FUNC_GET_INFO, res)
    }

    /// `sceMcOpen(port, slot, name, mode)`: the result is the descriptor.
    pub fn open(
        &mut self,
        m: &mut dyn GuestMem,
        port: i32,
        _slot: i32,
        name: u32,
        mode: u32,
    ) -> i32 {
        let name = String::from_utf8_lossy(&read_cstr(m, name)).into_owned();
        let p = (port & 1) as usize;
        let path = join(&self.cwd[p], &name);
        let res = match self.card(port) {
            Err(e) => e,
            Ok(card) => match card.nodes.get(&path) {
                Some(n) if n.is_dir => RES_NO_ENTRY,
                Some(_) => 0,
                None if mode & O_CREAT != 0 => {
                    let par = parent(&path).to_string();
                    if par != "/" && !card.nodes.get(&par).is_some_and(|n| n.is_dir) {
                        RES_NO_ENTRY
                    } else if card.free_clusters() <= 0 {
                        RES_FULL
                    } else {
                        card.nodes.insert(
                            path.clone(),
                            Node {
                                is_dir: false,
                                data: Vec::new(),
                            },
                        );
                        self.dirty[p] = true;
                        0
                    }
                }
                None => RES_NO_ENTRY,
            },
        };
        let res = if res == 0 {
            let fd = self.next_fd;
            self.next_fd += 1;
            self.files.insert(
                fd,
                McFile {
                    port: p,
                    path,
                    pos: 0,
                    flags: mode,
                },
            );
            fd
        } else {
            res
        };
        self.finish(FUNC_OPEN, res)
    }

    /// `sceMcClose(fd)`.
    pub fn close(&mut self, fd: i32) -> i32 {
        let res = if self.files.remove(&fd).is_some() {
            RES_OK
        } else {
            RES_BAD_FD
        };
        self.finish(FUNC_CLOSE, res)
    }

    /// `sceMcSeek(fd, offset, origin)`: the result is the new position.
    pub fn seek(&mut self, fd: i32, offset: i32, origin: i32) -> i32 {
        let res = match self.files.get(&fd).cloned() {
            None => RES_BAD_FD,
            Some(f) => {
                let size = self.cards[f.port]
                    .as_ref()
                    .and_then(|c| c.nodes.get(&f.path))
                    .map_or(0, |n| n.data.len() as i64);
                let base = match origin {
                    0 => 0,
                    1 => i64::from(f.pos),
                    _ => size,
                };
                let new = (base + i64::from(offset)).clamp(0, i64::from(i32::MAX));
                if let Some(f) = self.files.get_mut(&fd) {
                    f.pos = new as u32;
                }
                new as i32
            }
        };
        self.finish(FUNC_SEEK, res)
    }

    /// `sceMcRead(fd, buf, size)`: the result is the byte count.
    pub fn read(&mut self, m: &mut dyn GuestMem, fd: i32, buf: u32, size: i32) -> i32 {
        let res = match self.files.get(&fd).cloned() {
            None => RES_BAD_FD,
            Some(f) => {
                let data = self.cards[f.port]
                    .as_ref()
                    .and_then(|c| c.nodes.get(&f.path))
                    .map(|n| n.data.clone())
                    .unwrap_or_default();
                let start = (f.pos as usize).min(data.len());
                let end = (start + size.max(0) as usize).min(data.len());
                m.write_bytes(buf, &data[start..end]);
                if let Some(f) = self.files.get_mut(&fd) {
                    f.pos = end as u32;
                }
                (end - start) as i32
            }
        };
        self.finish(FUNC_READ, res)
    }

    /// `sceMcWrite(fd, buf, size)`: the result is the byte count.
    pub fn write(&mut self, m: &mut dyn GuestMem, fd: i32, buf: u32, size: i32) -> i32 {
        let res = match self.files.get(&fd).cloned() {
            None => RES_BAD_FD,
            Some(f) if f.flags & 3 == 1 => RES_BAD_FD,
            Some(f) => {
                let mut bytes = vec![0; size.max(0) as usize];
                m.read_bytes(buf, &mut bytes);
                let port = f.port;
                match self.cards[port]
                    .as_mut()
                    .and_then(|c| c.nodes.get_mut(&f.path))
                {
                    None => RES_NO_ENTRY,
                    Some(n) => {
                        let start = f.pos as usize;
                        if n.data.len() < start + bytes.len() {
                            n.data.resize(start + bytes.len(), 0);
                        }
                        n.data[start..start + bytes.len()].copy_from_slice(&bytes);
                        self.dirty[port] = true;
                        if let Some(f) = self.files.get_mut(&fd) {
                            f.pos += bytes.len() as u32;
                        }
                        bytes.len() as i32
                    }
                }
            }
        };
        self.finish(FUNC_WRITE, res)
    }

    /// `sceMcMkdir(port, slot, name)`.
    pub fn mkdir(&mut self, m: &mut dyn GuestMem, port: i32, _slot: i32, name: u32) -> i32 {
        let name = String::from_utf8_lossy(&read_cstr(m, name)).into_owned();
        let p = (port & 1) as usize;
        let path = join(&self.cwd[p], &name);
        let res = match self.card(port) {
            Err(e) => e,
            Ok(card) if card.nodes.contains_key(&path) => RES_EXISTS,
            Ok(card) => {
                card.nodes.insert(
                    path,
                    Node {
                        is_dir: true,
                        data: Vec::new(),
                    },
                );
                self.dirty[p] = true;
                RES_OK
            }
        };
        self.finish(FUNC_MKDIR, res)
    }

    /// `sceMcChdir(port, slot, newdir, olddir)`.
    pub fn chdir(
        &mut self,
        m: &mut dyn GuestMem,
        port: i32,
        _slot: i32,
        newdir: u32,
        olddir: u32,
    ) -> i32 {
        let p = (port & 1) as usize;
        if olddir != 0 {
            let old = self.cwd[p].clone();
            write_cstr(m, olddir, old.as_bytes());
        }
        let name = String::from_utf8_lossy(&read_cstr(m, newdir)).into_owned();
        let path = join(&self.cwd[p], &name);
        let res = match self.card(port) {
            Err(e) => e,
            Ok(card) if path == "/" || card.nodes.get(&path).is_some_and(|n| n.is_dir) => {
                self.cwd[p] = path;
                RES_OK
            }
            Ok(_) => RES_NO_ENTRY,
        };
        self.finish(FUNC_CHDIR, res)
    }

    /// `sceMcGetDir(port, slot, name, mode, maxent, table)`: the result is
    /// the number of `sceMcTblGetDir` entries (0x40 bytes each) written.
    #[allow(clippy::too_many_arguments)]
    pub fn get_dir(
        &mut self,
        m: &mut dyn GuestMem,
        port: i32,
        _slot: i32,
        name: u32,
        _mode: u32,
        maxent: i32,
        table: u32,
    ) -> i32 {
        let pat = String::from_utf8_lossy(&read_cstr(m, name)).into_owned();
        let p = (port & 1) as usize;
        let full = join(&self.cwd[p], &pat);
        let dir = parent(&full).to_string();
        let leaf = full.rsplit('/').next().unwrap_or("").to_string();
        let res = match self.card(port) {
            Err(e) => e,
            Ok(card) => {
                let mut entries: Vec<(String, u16, u32)> = Vec::new();
                if dir != "/" && card.nodes.get(&dir).is_some_and(|n| n.is_dir) {
                    for dot in [".", ".."] {
                        if wildcard(leaf.as_bytes(), dot.as_bytes()) {
                            entries.push((dot.to_string(), ATTR_DIR, 0));
                        }
                    }
                }
                let prefix = if dir == "/" {
                    String::from("/")
                } else {
                    format!("{dir}/")
                };
                for (path, node) in &card.nodes {
                    let Some(rest) = path.strip_prefix(&prefix) else {
                        continue;
                    };
                    if rest.is_empty()
                        || rest.contains('/')
                        || !wildcard(leaf.as_bytes(), rest.as_bytes())
                    {
                        continue;
                    }
                    let (attr, size) = if node.is_dir {
                        (ATTR_DIR, 0)
                    } else {
                        (ATTR_FILE, node.data.len() as u32)
                    };
                    entries.push((rest.to_string(), attr, size));
                }
                let n = entries.len().min(maxent.max(0) as usize);
                for (k, (name, attr, size)) in entries.iter().take(n).enumerate() {
                    let e = table.wrapping_add(k as u32 * 0x40);
                    m.write_bytes(e, &FIXED_DATE);
                    m.write_bytes(e.wrapping_add(8), &FIXED_DATE);
                    m.write_u32(e.wrapping_add(0x10), *size);
                    m.write_u16(e.wrapping_add(0x14), *attr);
                    m.write_u16(e.wrapping_add(0x16), 0);
                    m.write_u32(e.wrapping_add(0x18), 0);
                    m.write_u32(e.wrapping_add(0x1c), 0);
                    let mut nm = [0u8; 32];
                    let len = name.len().min(31);
                    nm[..len].copy_from_slice(&name.as_bytes()[..len]);
                    m.write_bytes(e.wrapping_add(0x20), &nm);
                }
                n as i32
            }
        };
        self.finish(FUNC_GET_DIR, res)
    }

    /// `sceMcFormat(port, slot)`.
    pub fn format(&mut self, port: i32, _slot: i32) -> i32 {
        let p = (port & 1) as usize;
        let res = match self.cards[p].as_mut() {
            None => RES_NO_CARD,
            Some(c) => {
                *c = Card::formatted();
                self.files.retain(|_, f| f.port != p);
                self.cwd[p] = String::from("/");
                self.dirty[p] = true;
                RES_OK
            }
        };
        self.finish(FUNC_FORMAT, res)
    }

    /// `sceMcSync(mode, cmd*, result*)`: 1 with the finished command, or -1
    /// when nothing is pending.
    pub fn sync(&mut self, m: &mut dyn GuestMem, _mode: i32, cmd: u32, result: u32) -> i32 {
        match self.pending.take() {
            Some((f, r)) => {
                if cmd != 0 {
                    m.write_u32(cmd, f as u32);
                }
                if result != 0 {
                    m.write_u32(result, r as u32);
                }
                SYNC_DONE
            }
            None => SYNC_NONE,
        }
    }
}

const TAG: u32 = u32::from_le_bytes(*b"MCS1");

impl MemoryCards {
    /// True while a card file is open or a command waits for `sceMcSync`.
    /// A save state that keeps the player's cards out of it is only taken
    /// when this is false, so loading it never leaves a handle pointing at
    /// a file that the current cards do not have.
    pub fn busy(&self) -> bool {
        !self.files.is_empty() || self.pending.is_some()
    }

    /// Carries over which cards still need writing to disk, for a load
    /// that keeps the current cards.
    /// Marks the card in `port` written (the host changed its files).
    pub fn mark_dirty(&mut self, port: usize) {
        if port < 2 {
            self.dirty[port] = true;
        }
    }

    pub fn keep_dirty_from(&mut self, other: &MemoryCards) {
        self.dirty = other.dirty;
    }
}

impl Snapshot for MemoryCards {
    fn save(&self, w: &mut Writer) {
        w.section(TAG);
        for p in 0..2 {
            match &self.cards[p] {
                Some(c) => {
                    w.bool(true);
                    c.save(w);
                }
                None => w.bool(false),
            }
            w.bool(self.seen[p]);
            w.bytes(self.cwd[p].as_bytes());
            w.bool(self.dirty[p]);
        }
        w.len(self.files.len());
        for (&fd, f) in &self.files {
            w.i32(fd);
            w.u8(f.port as u8);
            w.bytes(f.path.as_bytes());
            w.u32(f.pos);
            w.u32(f.flags);
        }
        w.i32(self.next_fd);
        match self.pending {
            Some((f, r)) => {
                w.bool(true);
                w.i32(f);
                w.i32(r);
            }
            None => w.bool(false),
        }
    }

    fn load(r: &mut Reader<'_>) -> Result<Self, SnapError> {
        r.section(TAG)?;
        let mut s = MemoryCards::default();
        let str_of = |b: Vec<u8>| String::from_utf8(b).map_err(|_| SnapError::Invalid("path"));
        for p in 0..2 {
            s.cards[p] = if r.bool()? {
                Some(Card::load(r)?)
            } else {
                None
            };
            s.seen[p] = r.bool()?;
            s.cwd[p] = str_of(r.bytes()?)?;
            s.dirty[p] = r.bool()?;
        }
        for _ in 0..r.len(1024)? {
            let fd = r.i32()?;
            let port = (r.u8()? & 1) as usize;
            let path = str_of(r.bytes()?)?;
            s.files.insert(
                fd,
                McFile {
                    port,
                    path,
                    pos: r.u32()?,
                    flags: r.u32()?,
                },
            );
        }
        s.next_fd = r.i32()?;
        s.pending = if r.bool()? {
            Some((r.i32()?, r.i32()?))
        } else {
            None
        };
        Ok(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mem::PagedMem;

    fn sync(mc: &mut MemoryCards, m: &mut PagedMem) -> (i32, i32) {
        assert_eq!(mc.sync(m, 0, 0x900, 0x904), SYNC_DONE);
        (m.read_u32(0x900) as i32, m.read_u32(0x904) as i32)
    }

    #[test]
    fn info_reports_new_card_once() {
        let mut m = PagedMem::new();
        let mut mc = MemoryCards::new();
        mc.get_info(&mut m, 0, 0, 0x800, 0x804, 0x808);
        assert_eq!(sync(&mut mc, &mut m), (FUNC_GET_INFO, RES_NO_CARD));
        mc.insert(0, Some(Card::formatted()));
        mc.get_info(&mut m, 0, 0, 0x800, 0x804, 0x808);
        assert_eq!(sync(&mut mc, &mut m), (FUNC_GET_INFO, RES_NEW_CARD));
        assert_eq!(m.read_u32(0x800), 2);
        assert_eq!(m.read_u32(0x804), FREE_EMPTY as u32);
        assert_eq!(m.read_u32(0x808), 1);
        mc.get_info(&mut m, 0, 0, 0x800, 0x804, 0x808);
        assert_eq!(sync(&mut mc, &mut m), (FUNC_GET_INFO, RES_OK));
        assert_eq!(mc.sync(&mut m, 0, 0x900, 0x904), SYNC_NONE);
    }

    #[test]
    fn save_and_load_a_file() {
        let mut m = PagedMem::new();
        let mut mc = MemoryCards::new();
        mc.insert(0, Some(Card::formatted()));
        write_cstr(&mut m, 0x100, b"/BESLES-52950");
        mc.mkdir(&mut m, 0, 0, 0x100);
        assert_eq!(sync(&mut mc, &mut m), (FUNC_MKDIR, RES_OK));
        mc.mkdir(&mut m, 0, 0, 0x100);
        assert_eq!(sync(&mut mc, &mut m).1, RES_EXISTS);
        write_cstr(&mut m, 0x100, b"/BESLES-52950/BESLES-52950");
        mc.open(&mut m, 0, 0, 0x100, O_CREAT | O_WRONLY);
        let (f, fd) = sync(&mut mc, &mut m);
        assert_eq!(f, FUNC_OPEN);
        assert!(fd >= 0);
        m.write_bytes(0x2000, b"SAVEDATA");
        mc.write(&mut m, fd, 0x2000, 8);
        assert_eq!(sync(&mut mc, &mut m), (FUNC_WRITE, 8));
        mc.close(fd);
        sync(&mut mc, &mut m);
        assert_eq!(mc.take_dirty(), vec![0]);

        mc.open(&mut m, 0, 0, 0x100, 1);
        let (_, fd) = sync(&mut mc, &mut m);
        mc.seek(fd, 4, 0);
        assert_eq!(sync(&mut mc, &mut m), (FUNC_SEEK, 4));
        mc.read(&mut m, fd, 0x3000, 100);
        assert_eq!(sync(&mut mc, &mut m), (FUNC_READ, 4));
        let mut b = [0; 4];
        m.read_bytes(0x3000, &mut b);
        assert_eq!(&b, b"DATA");
        mc.write(&mut m, fd, 0x2000, 1);
        assert_eq!(sync(&mut mc, &mut m).1, RES_BAD_FD, "read-only handle");

        write_cstr(&mut m, 0x100, b"/BESLES-52950/*");
        mc.get_dir(&mut m, 0, 0, 0x100, 0, 18, 0x4000);
        assert_eq!(sync(&mut mc, &mut m), (FUNC_GET_DIR, 3));
        assert_eq!(&read_cstr(&mut m, 0x4020), b".");
        assert_eq!(&read_cstr(&mut m, 0x40a0), b"BESLES-52950");
        assert_eq!(m.read_u32(0x4090), 8);
        assert_eq!(m.read_u16(0x4094), ATTR_FILE);

        write_cstr(&mut m, 0x100, b"BES*");
        mc.get_dir(&mut m, 0, 0, 0x100, 0, 18, 0x4000);
        assert_eq!(sync(&mut mc, &mut m).1, 1);
        assert_eq!(m.read_u16(0x4014), ATTR_DIR);
    }

    #[test]
    fn chdir_and_relative_paths() {
        let mut m = PagedMem::new();
        let mut mc = MemoryCards::new();
        mc.insert(1, Some(Card::formatted()));
        write_cstr(&mut m, 0x100, b"SAVE");
        mc.mkdir(&mut m, 1, 0, 0x100);
        sync(&mut mc, &mut m);
        mc.chdir(&mut m, 1, 0, 0x100, 0x200);
        assert_eq!(sync(&mut mc, &mut m), (FUNC_CHDIR, RES_OK));
        assert_eq!(&read_cstr(&mut m, 0x200), b"/");
        write_cstr(&mut m, 0x100, b"icon.sys");
        mc.open(&mut m, 1, 0, 0x100, O_CREAT | O_RDWR);
        sync(&mut mc, &mut m);
        assert!(mc.cards[1]
            .as_ref()
            .unwrap()
            .nodes
            .contains_key("/SAVE/icon.sys"));
    }

    #[test]
    fn unformatted_and_format() {
        let mut m = PagedMem::new();
        let mut mc = MemoryCards::new();
        mc.insert(0, Some(Card::default()));
        write_cstr(&mut m, 0x100, b"/X");
        mc.mkdir(&mut m, 0, 0, 0x100);
        assert_eq!(sync(&mut mc, &mut m).1, RES_UNFORMATTED);
        mc.format(0, 0);
        assert_eq!(sync(&mut mc, &mut m), (FUNC_FORMAT, RES_OK));
        mc.mkdir(&mut m, 0, 0, 0x100);
        assert_eq!(sync(&mut mc, &mut m).1, RES_OK);
    }

    #[test]
    fn wildcard_matching() {
        assert!(wildcard(b"*", b"abc"));
        assert!(wildcard(b"BES*", b"BESLES-52950"));
        assert!(wildcard(b"a?c", b"abc"));
        assert!(!wildcard(b"a?c", b"ac"));
        assert!(!wildcard(b"BES*", b"BAS"));
    }

    #[test]
    fn snapshot_round_trip() {
        let mut m = PagedMem::new();
        let mut mc = MemoryCards::new();
        mc.insert(0, Some(Card::formatted()));
        write_cstr(&mut m, 0x100, b"/F");
        mc.open(&mut m, 0, 0, 0x100, O_CREAT | O_RDWR);
        let back = MemoryCards::from_bytes(&mc.to_bytes()).unwrap();
        assert_eq!(back, mc);
    }
}
