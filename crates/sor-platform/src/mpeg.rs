//! libmpeg replacement: plays the game's PSS movies.
//!
//! The game's own movie code (`Cms_MovieStream` and friends) is ported and
//! runs as it did on the console: it streams the `.PSS` file into a ring,
//! asks libmpeg to demultiplex it, copies the video elementary stream into
//! its DMA buffers, sends those to the IPU over DMA channel 4, and asks
//! libmpeg for one decoded picture at a time.
//!
//! This module stands in for libmpeg and the IPU. It does not follow the
//! original decoder: it only has to accept the same calls and produce the
//! same results.
//!
//! * `sceMpegDemuxPssRing` parses the PSS packs (MPEG-2 program stream) and
//!   hands every video and audio PES payload to the callback the game
//!   registered for that stream type, exactly as libmpeg does.
//! * Whatever the game sends to the IPU (DMA channel 4) is collected as the
//!   MPEG-2 video elementary stream ([`Mpeg::ipu_dma`]).
//! * `sceMpegGetPicture` decodes the next picture of that stream with a
//!   pure-Rust MPEG-2 decoder (`filmcraft-mpeg2v`) and writes it as RGBA32
//!   macroblocks (16x16 pixels, 1 KiB each, one column of macroblocks after
//!   another), the layout the IPU's colour-space conversion produced and the
//!   game's `Cms_MovieSetImage` uploads. When the stream runs dry it calls
//!   the game's "no data" callback, which refills the IPU, just as libmpeg
//!   did.
//!
//! Guest callbacks can only be called by the runtime, so the two entries
//! that call them are driven as small state machines: the runtime calls
//! [`Mpeg::demux_step`] / [`Mpeg::picture_step`], performs the guest call
//! they ask for, and calls again with its result.
//!
//! The decoder state is host state and is not part of save states (a save
//! state loaded in the middle of a movie keeps the decoder as it is).

use std::collections::{BTreeMap, VecDeque};

use filmcraft_mpeg2v as m2v;

use crate::mem::GuestMem;

/// Retail addresses of the libmpeg entries handled here.
pub const SCE_MPEG_CREATE: u32 = 0x108be8;
pub const SCE_MPEG_INIT: u32 = 0x109790;
/// `sceMpegDelete(mp)` (unnamed in the symbol table; `Cms_MovieDelete`'s
/// thunk at 0x30fd20 calls it with the stream's `sceMpeg` when a movie ends).
pub const SCE_MPEG_DELETE: u32 = 0x109840;
pub const SCE_MPEG_GET_PICTURE: u32 = 0x109888;
pub const SCE_MPEG_RESET: u32 = 0x109928;
pub const SCE_MPEG_IS_END: u32 = 0x1099a8;
pub const SCE_MPEG_ADD_CALLBACK: u32 = 0x109a00;
pub const SCE_MPEG_DEMUX_PSS_RING: u32 = 0x10da80;
pub const SCE_MPEG_ADD_STR_CALLBACK: u32 = 0x10de80;
/// The libmpeg routines ee-oracle can run (no hardware, so not platform
/// entries); the runtime sends them to [`Mpeg::call`] as well.
pub const UNGUARDED: [u32; 4] = [
    SCE_MPEG_DELETE,
    SCE_MPEG_IS_END,
    SCE_MPEG_ADD_CALLBACK,
    SCE_MPEG_ADD_STR_CALLBACK,
];

/// `sceMpegCbType`.
pub const CB_ERROR: u32 = 0;
pub const CB_NODATA: u32 = 1;
pub const CB_STR: u32 = 6;

/// `sceMpegStrType`.
pub const STR_M2V: u32 = 0;
pub const STR_PCM: u32 = 2;
pub const STR_ADPCM: u32 = 3;

/// `sceMpeg` member offsets (checked against sor-types in the tests).
const MP_WIDTH: u32 = 0x0;
const MP_HEIGHT: u32 = 0x4;
const MP_FRAME_COUNT: u32 = 0x8;
const MP_PTS: u32 = 0x10;
const MP_DTS: u32 = 0x18;

/// Where in the work area given to `sceMpegCreate` the callback record and
/// the PES copy go. libmpeg kept its decoder state there; this module keeps
/// its state on the host, so the area is free.
const WORK_CBDATA: u32 = 0x0;
const WORK_PES: u32 = 0x40;
/// Largest PES packet (16-bit length plus its 6-byte prefix).
const PES_MAX: usize = 0x10000 + 6;

/// A guest function and its user argument.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Callback {
    pub func: u32,
    pub data: u32,
}

/// A guest call the runtime must make for an mpeg entry, then report its
/// result back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Call `func(args[0], args[1], args[2])` and pass its `$v0` to the
    /// next step.
    Call { func: u32, args: [u32; 3] },
    /// The entry returns this value.
    Return(u64),
}

/// One `sceMpeg` handle (keyed by its guest address).
struct Stream {
    work: u32,
    work_size: u32,
    callbacks: [Callback; 8],
    /// (type, channel) -> callback.
    str_callbacks: Vec<(u32, u32, Callback)>,
    video: VideoStream,
    frame_count: i32,
    /// The audio codec of private stream 1 (from its `SShd` header).
    audio_type: Option<u32>,
    /// A packet cut off at the end of the last demux call.
    carry: Vec<u8>,
}

impl Stream {
    fn new(work: u32, work_size: u32) -> Self {
        Stream {
            work,
            work_size,
            callbacks: [Callback::default(); 8],
            str_callbacks: Vec::new(),
            video: VideoStream::new(),
            frame_count: 0,
            audio_type: None,
            carry: Vec::new(),
        }
    }

    fn str_callback(&self, ty: u32, ch: u32) -> Option<Callback> {
        self.str_callbacks
            .iter()
            .find(|c| c.0 == ty && c.1 == ch)
            .or_else(|| self.str_callbacks.iter().find(|c| c.0 == ty))
            .map(|c| c.2)
    }
}

/// A demux call in progress.
struct DemuxJob {
    mp: u32,
    /// The bytes handed in this call, after any carried-over packet.
    data: Vec<u8>,
    /// How many of `data` came from the carry (not counted as consumed).
    carried: usize,
    pos: usize,
    /// Start of the packet whose callback is running.
    pending: Option<usize>,
    /// Bytes of the call's input reported as consumed when it ends.
    size: usize,
}

/// A `sceMpegGetPicture` call in progress.
struct PictureJob {
    mp: u32,
    buf: u32,
    mb_count: u32,
    /// IPU bytes seen when the last "no data" callback was made.
    ipu_mark: u64,
    dry_calls: u32,
}

/// libmpeg and the IPU.
#[derive(Default)]
pub struct Mpeg {
    streams: BTreeMap<u32, Stream>,
    /// Video elementary stream bytes sent to the IPU not yet taken by a
    /// stream's decoder.
    ipu: Vec<u8>,
    /// Every byte the IPU has received (progress marker).
    ipu_total: u64,
    demux: Option<DemuxJob>,
    picture: Option<PictureJob>,
    /// Pictures decoded, for the host's statistics.
    pub pictures: u64,
    /// The PC way (`movies` native): pictures go to the renderer as they
    /// come out of the decoder ([`Mpeg::shown`]) and are not written into
    /// guest memory as IPU macroblocks. Off = the PS2 way (the game's
    /// buffer gets the macroblocks it would have had from the IPU).
    pub host_pictures: bool,
    /// The last pictures decoded, by the guest buffer they were asked into
    /// (the game alternates buffers).
    recent: VecDeque<std::sync::Arc<HostPicture>>,
    /// Movies by the start of their video stream (see [`movie_key`]).
    pub movie_ids: std::sync::Arc<std::collections::HashMap<u64, (u8, u16)>>,
    /// The movie playing (bank, index), when [`Mpeg::movie_ids`] knows it.
    pub movie: Option<(u8, u16)>,
    /// The first [`KEY_BYTES`] video bytes of the stream (to know it).
    head: Vec<u8>,
}

/// A decoded picture as the decoder gave it (YCbCr planes).
#[derive(Debug)]
pub struct HostPicture {
    /// The guest buffer it was asked into, and its size in macroblocks
    /// (the game uploads from there: `image` in `Cms_MovieSetImage`).
    pub buf: u32,
    pub mb: [u32; 2],
    pub width: u32,
    pub height: u32,
    pub chroma: [u32; 2],
    pub y: Vec<u8>,
    pub cb: Vec<u8>,
    pub cr: Vec<u8>,
    /// The stream's picture count when it came out (1 = first).
    pub number: u32,
    pub movie: Option<(u8, u16)>,
}

impl HostPicture {
    /// The field `Cms_MovieSetImage` uploads from `image`: the game sends
    /// the top `mb_rows / 2` macroblocks of each column from `buf` (top
    /// field) or from half a column further (bottom field). Rows of a
    /// field in luma and chroma planes: `(y, cb, cr, half)`.
    pub fn field_at(&self, image: u32) -> Option<(u8, FieldPlanes)> {
        let off = image.wrapping_sub(self.buf);
        let size = self.mb[0] * self.mb[1] * 0x400;
        if off >= size {
            return None;
        }
        let rows = self.mb[1] / 2;
        let half = u8::from((off / 0x400) % self.mb[1].max(1) >= rows && rows > 0);
        let h = self.height / 2;
        let ch = self.chroma[1] / 2;
        let (y0, c0) = (u32::from(half) * h, u32::from(half) * ch);
        let w = self.width as usize;
        let cw = self.chroma[0] as usize;
        let y = self.y[y0 as usize * w..(y0 + h) as usize * w].to_vec();
        let cb = self.cb[c0 as usize * cw..(c0 + ch) as usize * cw].to_vec();
        let cr = self.cr[c0 as usize * cw..(c0 + ch) as usize * cw].to_vec();
        Some((half, FieldPlanes { width: self.width, height: h, chroma: [self.chroma[0], ch], y, cb, cr }))
    }
}

/// One field of a picture: YCbCr planes.
#[derive(Debug, Clone)]
pub struct FieldPlanes {
    pub width: u32,
    pub height: u32,
    pub chroma: [u32; 2],
    pub y: Vec<u8>,
    pub cb: Vec<u8>,
    pub cr: Vec<u8>,
}

/// Video bytes a movie is known by.
pub const KEY_BYTES: usize = 4096;

/// A movie's key: FNV-1a of the first [`KEY_BYTES`] bytes of its video
/// elementary stream (what the game feeds the IPU first).
pub fn movie_key(es: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for &b in &es[..es.len().min(KEY_BYTES)] {
        h = (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3);
    }
    h
}

/// The key of a `.pss` file's movie from its first bytes (`None` when
/// fewer than [`KEY_BYTES`] video bytes are in `data`).
pub fn pss_key(data: &[u8]) -> Option<u64> {
    let mut es = Vec::with_capacity(KEY_BYTES);
    let mut p = 0;
    while es.len() < KEY_BYTES {
        match next_packet(&data[p..]) {
            Packet::Incomplete | Packet::End => return None,
            Packet::Skip(k) | Packet::Junk(k) => p += k,
            Packet::Pes { len, stream_id, payload, .. } => {
                if (0xe0..=0xef).contains(&stream_id) {
                    es.extend_from_slice(&data[p + payload..p + len]);
                }
                p += len;
            }
        }
    }
    Some(movie_key(&es))
}

/// Keys of the movies in `game/IMAGE0..2/NNNN.pss` (reads 256 KiB of each).
pub fn movie_ids(game: &std::path::Path) -> std::collections::HashMap<u64, (u8, u16)> {
    use std::io::Read;
    let mut out = std::collections::HashMap::new();
    for bank in 0u8..=2 {
        let Ok(rd) = std::fs::read_dir(game.join(format!("IMAGE{bank}"))) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            if !p.extension().is_some_and(|x| x.eq_ignore_ascii_case("pss")) {
                continue;
            }
            let Some(index) = p.file_stem().and_then(|s| s.to_str()).and_then(|s| s.parse::<u16>().ok()) else { continue };
            let mut buf = vec![0u8; 256 * 1024];
            let Ok(mut f) = std::fs::File::open(&p) else { continue };
            let mut n = 0;
            while n < buf.len() {
                match f.read(&mut buf[n..]) {
                    Ok(0) | Err(_) => break,
                    Ok(k) => n += k,
                }
            }
            if let Some(k) = pss_key(&buf[..n]) {
                out.insert(k, (bank, index));
            }
        }
    }
    out
}

impl std::fmt::Debug for Mpeg {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Mpeg")
            .field("streams", &self.streams.len())
            .field("ipu", &self.ipu.len())
            .field("pictures", &self.pictures)
            .field("movie", &self.movie)
            .finish_non_exhaustive()
    }
}

impl Mpeg {
    pub fn new() -> Self {
        Self::default()
    }

    /// No movie stream is open (a snapshot can be taken: decoder state is
    /// host state and is not saved).
    pub fn idle(&self) -> bool {
        self.streams.is_empty()
    }

    /// Closes every movie stream and drops what the decoder held (a save
    /// state was loaded: none of it belongs to the game now).
    pub fn close_all(&mut self) {
        self.streams.clear();
        self.ipu.clear();
        self.demux = None;
        self.picture = None;
        self.recent.clear();
        self.movie = None;
        self.head.clear();
    }

    /// The entries this module answers directly (no guest calls).
    pub fn call(&mut self, mem: &mut dyn GuestMem, addr: u32, a: &[u64]) -> Option<u64> {
        let u = |i: usize| a.get(i).copied().unwrap_or(0) as u32;
        Some(match addr {
            SCE_MPEG_CREATE => {
                let (mp, work, size) = (u(0), u(1), u(2));
                for off in (0..0x40).step_by(4) {
                    mem.write_u32(mp.wrapping_add(off), 0);
                }
                self.streams.insert(mp, Stream::new(work, size));
                self.ipu.clear();
                self.head.clear();
                self.movie = None;
                self.recent.clear();
                u64::from(mp)
            }
            SCE_MPEG_INIT => 0,
            SCE_MPEG_DELETE => {
                self.streams.remove(&u(0));
                self.ipu.clear();
                self.head.clear();
                self.movie = None;
                self.recent.clear();
                0
            }
            SCE_MPEG_RESET => {
                let mp = u(0);
                if let Some(s) = self.streams.get_mut(&mp) {
                    s.video = VideoStream::new();
                    s.frame_count = 0;
                    s.audio_type = None;
                    s.carry.clear();
                }
                mem.write_u32(mp.wrapping_add(MP_FRAME_COUNT), 0);
                self.ipu.clear();
                // A restart from the top is the same movie again; anything
                // else is told by its first bytes.
                self.head.clear();
                self.recent.clear();
                0
            }
            SCE_MPEG_IS_END => {
                let end = self.streams.get(&u(0)).map_or(true, |s| s.video.at_end());
                u64::from(end)
            }
            SCE_MPEG_ADD_CALLBACK => {
                let (mp, ty, func, data) = (u(0), u(1), u(2), u(3));
                let s = self.stream(mp);
                match s.callbacks.get_mut(ty as usize) {
                    Some(slot) => u64::from(std::mem::replace(slot, Callback { func, data }).func),
                    None => 0,
                }
            }
            SCE_MPEG_ADD_STR_CALLBACK => {
                let (mp, ty, ch, func, data) = (u(0), u(1), u(2), u(3), u(4));
                let s = self.stream(mp);
                let cb = Callback { func, data };
                let old = match s.str_callbacks.iter_mut().find(|c| c.0 == ty && c.1 == ch) {
                    Some(c) => std::mem::replace(&mut c.2, cb).func,
                    None => {
                        s.str_callbacks.push((ty, ch, cb));
                        0
                    }
                };
                u64::from(old)
            }
            _ => return None,
        })
    }

    fn stream(&mut self, mp: u32) -> &mut Stream {
        self.streams.entry(mp).or_insert_with(|| Stream::new(0, 0))
    }

    /// A finished DMA transfer to the IPU (channel 4): video elementary
    /// stream bytes.
    pub fn ipu_dma(&mut self, data: &[u8]) {
        self.ipu.extend_from_slice(data);
        self.ipu_total += data.len() as u64;
        if self.head.len() < KEY_BYTES {
            let n = (KEY_BYTES - self.head.len()).min(data.len());
            self.head.extend_from_slice(&data[..n]);
            if self.head.len() == KEY_BYTES {
                if let Some(&id) = self.movie_ids.get(&movie_key(&self.head)) {
                    self.movie = Some(id);
                }
            }
        }
    }

    /// The picture the game uploads from guest address `image`
    /// (`Cms_MovieSetImage`), as the decoder made it.
    pub fn shown(&self, image: u32) -> Option<&std::sync::Arc<HostPicture>> {
        self.recent.iter().rev().find(|p| image.wrapping_sub(p.buf) < p.mb[0] * p.mb[1] * 0x400)
    }

    /// `sceMpegDemuxPssRing(mp, start, size, ring, ring_size)`. Start with
    /// `ret = None` and the call's arguments; while it answers
    /// [`Step::Call`], make the call and come back with its result.
    pub fn demux_step(&mut self, mem: &mut dyn GuestMem, args: &[u64], ret: Option<u64>) -> Step {
        let u = |i: usize| args.get(i).copied().unwrap_or(0) as u32;
        let mut job = match (self.demux.take(), ret) {
            (Some(job), Some(r)) => {
                if r as u32 == 0 {
                    // The callback could not take the packet: stop before it.
                    let at = job.pending.unwrap_or(job.pos);
                    let mp = job.mp;
                    return Step::Return(self.demux_end(mp, job, at, false));
                }
                job
            }
            _ => {
                let (mp, start, size, ring, ring_size) = (u(0), u(1), u(2) as usize, u(3), u(4));
                let mut data = std::mem::take(&mut self.stream(mp).carry);
                let carried = data.len();
                data.resize(carried + size, 0);
                read_ring(mem, &mut data[carried..], start, ring, ring_size);
                DemuxJob {
                    mp,
                    data,
                    carried,
                    pos: 0,
                    pending: None,
                    size,
                }
            }
        };
        job.pending = None;
        loop {
            let p = job.pos;
            let mp = job.mp;
            match next_packet(&job.data[p..]) {
                Packet::Incomplete => return Step::Return(self.demux_end(mp, job, p, true)),
                Packet::End => return Step::Return(self.demux_end(mp, job, p + 4, false)),
                Packet::Junk(n) | Packet::Skip(n) => job.pos += n,
                Packet::Pes { len, stream_id, payload, pts, dts } => {
                    job.pos += len;
                    let pes = &job.data[p..p + len];
                    let s = self.streams.get_mut(&mp).expect("stream");
                    let (ty, ch) = match stream_id {
                        0xe0..=0xef => (STR_M2V, u32::from(stream_id & 0xf)),
                        0xbd => {
                            let body = &pes[payload..];
                            if body.len() >= 12 && &body[4..8] == b"SShd" {
                                let codec = u32::from_le_bytes([body[12], body[13], body[14], body[15]]);
                                s.audio_type = Some(if codec == 0x10 { STR_ADPCM } else { STR_PCM });
                            }
                            let ch = body.get(1).map_or(0, |b| u32::from(b & 0xf));
                            (s.audio_type.unwrap_or(STR_ADPCM), ch)
                        }
                        _ => continue,
                    };
                    let Some(cb) = s.str_callback(ty, ch) else {
                        continue;
                    };
                    if s.work == 0 || (s.work_size as usize) < WORK_PES as usize + PES_MAX {
                        continue;
                    }
                    let (cbd, at) = (s.work + WORK_CBDATA, s.work + WORK_PES);
                    mem.write_bytes(at, pes);
                    mem.write_u32(cbd, CB_STR);
                    mem.write_u32(cbd + 4, at);
                    mem.write_u32(cbd + 8, at + payload as u32);
                    mem.write_u32(cbd + 12, (len - payload) as u32);
                    mem.write_u64(cbd + 16, pts as u64);
                    mem.write_u64(cbd + 24, dts as u64);
                    job.pending = Some(p);
                    self.demux = Some(job);
                    return Step::Call {
                        func: cb.func,
                        args: [mp, cbd, cb.data],
                    };
                }
            }
        }
    }

    /// Ends a demux call at `at` (an offset into the job's data). With
    /// `carry`, the bytes from `at` on are kept for the next call and the
    /// whole input counts as consumed.
    fn demux_end(&mut self, mp: u32, job: DemuxJob, at: usize, carry: bool) -> u64 {
        let s = self.stream(mp);
        if carry {
            s.carry = job.data[at..].to_vec();
            return job.size as u64;
        }
        s.carry.clear();
        at.saturating_sub(job.carried).min(job.size) as u64
    }

    /// `sceMpegGetPicture(mp, rgb32, mb_count)`, driven like
    /// [`Mpeg::demux_step`]. Returns 0 with a picture written, -1 when the
    /// stream has no more pictures.
    pub fn picture_step(&mut self, mem: &mut dyn GuestMem, args: &[u64], ret: Option<u64>) -> Step {
        let u = |i: usize| args.get(i).copied().unwrap_or(0) as u32;
        let mut job = match (self.picture.take(), ret) {
            (Some(job), Some(_)) => job,
            _ => PictureJob {
                mp: u(0),
                buf: u(1),
                mb_count: u(2),
                ipu_mark: u64::MAX,
                dry_calls: 0,
            },
        };
        let mp = job.mp;
        if !self.streams.contains_key(&mp) {
            return Step::Return(-1i64 as u64);
        }
        let ipu = std::mem::take(&mut self.ipu);
        let ipu_total = self.ipu_total;
        let s = self.streams.get_mut(&mp).expect("stream");
        s.video.push(&ipu);
        // Two "no data" calls in a row that brought nothing: the game has no
        // more to send (end of file, or it is stopping the movie).
        let starved = job.dry_calls >= 2;
        if let Some(pic) = s.video.next_picture(starved) {
            let pts = pic.pts;
            s.frame_count += 1;
            if !self.host_pictures {
                write_picture(mem, &pic, job.buf, job.mb_count);
            }
            let hp = HostPicture {
                buf: job.buf,
                mb: [pic.width.div_ceil(16), pic.height.div_ceil(16)],
                width: pic.width,
                height: pic.height,
                chroma: [pic.chroma_width(), pic.chroma_height()],
                number: s.frame_count as u32,
                movie: self.movie,
                y: pic.y,
                cb: pic.cb,
                cr: pic.cr,
            };
            let pic_w = hp.width;
            let pic_h = hp.height;
            self.recent.retain(|p| p.buf != hp.buf);
            self.recent.push_back(std::sync::Arc::new(hp));
            while self.recent.len() > 4 {
                self.recent.pop_front();
            }
            mem.write_u32(mp + MP_WIDTH, pic_w.next_multiple_of(16));
            mem.write_u32(mp + MP_HEIGHT, pic_h.next_multiple_of(16));
            mem.write_u32(mp + MP_FRAME_COUNT, s.frame_count as u32);
            mem.write_u64(mp + MP_PTS, pts as u64);
            mem.write_u64(mp + MP_DTS, pts as u64);
            self.pictures += 1;
            if self.pictures % 30 == 1 && std::env::var_os("SOR_MPEG_LOG").is_some() {
                eprintln!(
                    "[mpeg] picture {} ({}x{}) of stream {mp:#x}, {} MB to {:#x} (room for {}), ipu {} bytes",
                    s.frame_count, pic_w, pic_h,
                    (pic_w.div_ceil(16) * pic_h.div_ceil(16)), job.buf, job.mb_count, ipu_total
                );
            }
            return Step::Return(0);
        }
        if starved || s.video.at_end() {
            if std::env::var_os("SOR_MPEG_LOG").is_some() {
                eprintln!("[mpeg] end of stream {mp:#x} after {} pictures (starved {starved})", s.frame_count);
            }
            s.video.finished = true;
            return Step::Return(-1i64 as u64);
        }
        let nodata = s.callbacks[CB_NODATA as usize];
        if nodata.func == 0 {
            s.video.finished = true;
            return Step::Return(-1i64 as u64);
        }
        if job.ipu_mark == ipu_total {
            job.dry_calls += 1;
        } else {
            job.dry_calls = 0;
        }
        job.ipu_mark = ipu_total;
        let cbd = s.work + WORK_CBDATA;
        mem.write_u32(cbd, CB_NODATA);
        self.picture = Some(job);
        Step::Call {
            func: nodata.func,
            args: [mp, cbd, nodata.data],
        }
    }
}

/// Copies `out.len()` bytes from the ring buffer `[ring, ring + ring_size)`
/// starting at `start`, wrapping at its end.
fn read_ring(mem: &mut dyn GuestMem, out: &mut [u8], start: u32, ring: u32, ring_size: u32) {
    let mut off = start.wrapping_sub(ring);
    if ring_size == 0 || off >= ring_size {
        mem.read_bytes(start, out);
        return;
    }
    let mut done = 0;
    while done < out.len() {
        let n = ((ring_size - off) as usize).min(out.len() - done);
        mem.read_bytes(ring + off, &mut out[done..done + n]);
        done += n;
        off = 0;
    }
}

/// One step of program-stream parsing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Packet {
    /// Not enough bytes for the next packet.
    Incomplete,
    /// Program end code (4 bytes).
    End,
    /// A pack header, system header, padding or other packet of `n` bytes.
    Skip(usize),
    /// `n` bytes that are not a start code (resynchronising).
    Junk(usize),
    /// A PES packet of `len` bytes whose payload starts at `payload`.
    Pes {
        len: usize,
        stream_id: u8,
        payload: usize,
        pts: i64,
        dts: i64,
    },
}

/// Parses the packet at the start of `b`.
pub fn next_packet(b: &[u8]) -> Packet {
    if b.len() < 4 {
        return Packet::Incomplete;
    }
    if b[..3] != [0, 0, 1] {
        let n = b[1..]
            .windows(3)
            .position(|w| w == [0, 0, 1])
            .map_or(b.len() - 2, |i| i + 1);
        return Packet::Junk(n);
    }
    match b[3] {
        0xb9 => Packet::End,
        0xba => {
            // MPEG-2 pack header (14 bytes + stuffing) or MPEG-1 (12).
            if b.len() < 14 {
                return Packet::Incomplete;
            }
            let n = if b[4] & 0xc0 == 0x40 { 14 + (b[13] & 7) as usize } else { 12 };
            if b.len() < n {
                Packet::Incomplete
            } else {
                Packet::Skip(n)
            }
        }
        id if id >= 0xbb => {
            if b.len() < 6 {
                return Packet::Incomplete;
            }
            let len = 6 + ((b[4] as usize) << 8 | b[5] as usize);
            if b.len() < len {
                return Packet::Incomplete;
            }
            let is_pes = matches!(id, 0xbd | 0xc0..=0xef);
            if !is_pes {
                return Packet::Skip(len);
            }
            let (payload, pts, dts) = pes_header(&b[..len]);
            Packet::Pes {
                len,
                stream_id: id,
                payload,
                pts,
                dts,
            }
        }
        _ => Packet::Junk(4),
    }
}

/// Offset of a PES packet's payload and its PTS/DTS (-1 when absent).
fn pes_header(p: &[u8]) -> (usize, i64, i64) {
    let ts = |b: &[u8]| -> i64 {
        (i64::from(b[0] >> 1 & 7) << 30)
            | (i64::from(b[1]) << 22)
            | (i64::from(b[2] >> 1) << 15)
            | (i64::from(b[3]) << 7)
            | i64::from(b[4] >> 1)
    };
    if p.len() >= 9 && p[6] & 0xc0 == 0x80 {
        // MPEG-2 PES header.
        let hl = p[8] as usize;
        let payload = (9 + hl).min(p.len());
        let flags = p[7] >> 6;
        let pts = if flags & 2 != 0 && p.len() >= 14 { ts(&p[9..14]) } else { -1 };
        let dts = if flags == 3 && p.len() >= 19 { ts(&p[14..19]) } else { pts };
        return (payload, pts, dts);
    }
    // MPEG-1: stuffing, optional STD buffer, then timestamps.
    let mut i = 6;
    while i < p.len() && p[i] == 0xff {
        i += 1;
    }
    if i + 1 < p.len() && p[i] & 0xc0 == 0x40 {
        i += 2;
    }
    match p.get(i).map(|b| b >> 4) {
        Some(2) if i + 5 <= p.len() => (i + 5, ts(&p[i..]), ts(&p[i..])),
        Some(3) if i + 10 <= p.len() => (i + 10, ts(&p[i..]), ts(&p[i + 5..])),
        _ => ((i + 1).min(p.len()), -1, -1),
    }
}

const SEQUENCE_END: [u8; 4] = [0, 0, 1, 0xb7];

/// The video elementary stream of one movie and its decoder.
pub struct VideoStream {
    es: Vec<u8>,
    dec: m2v::Decoder,
    ready: VecDeque<m2v::Picture>,
    /// The sequence end code went into the decoder.
    ended: bool,
    /// No more pictures will come (end reached or the game stopped feeding).
    finished: bool,
}

impl Default for VideoStream {
    fn default() -> Self {
        Self::new()
    }
}

impl VideoStream {
    pub fn new() -> Self {
        let mut dec = m2v::Decoder::new();
        dec.set_threads(false);
        VideoStream {
            es: Vec::new(),
            dec,
            ready: VecDeque::new(),
            ended: false,
            finished: false,
        }
    }

    /// Appends elementary-stream bytes.
    pub fn push(&mut self, data: &[u8]) {
        self.es.extend_from_slice(data);
    }

    /// No picture is left to return.
    pub fn at_end(&self) -> bool {
        self.ready.is_empty() && (self.finished || (self.ended && self.es.is_empty()))
    }

    /// The next picture in display order. With `flush`, the bytes held are
    /// all there is: the last access unit is decoded and the reorder queue
    /// emptied.
    pub fn next_picture(&mut self, flush: bool) -> Option<m2v::Picture> {
        while self.ready.is_empty() && !self.ended {
            let units = m2v::access_units(&self.es);
            let has_end = find(&self.es, &SEQUENCE_END).is_some();
            // The last unit is whole once a sequence end follows it (or the
            // stream is being flushed); the others once the next one starts.
            let whole = if has_end || flush { units.len() } else { units.len().saturating_sub(1) };
            if whole == 0 {
                if has_end || flush {
                    self.finish();
                }
                break;
            }
            // One unit at a time: pictures come out as soon as the reorder
            // queue allows.
            let r = units[0].clone();
            if let Ok(pics) = self.dec.decode(&self.es[r.start..r.end], 0) {
                self.ready.extend(pics);
            }
            let ended_here = find(&self.es[r.start..r.end], &SEQUENCE_END).is_some();
            self.es.drain(..r.end);
            if ended_here || (flush && self.es.is_empty()) {
                self.finish();
            }
        }
        self.ready.pop_front()
    }

    fn finish(&mut self) {
        self.ended = true;
        self.ready.extend(self.dec.flush());
        self.es.clear();
    }
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

/// Writes `pic` as RGBA32 macroblocks at `buf`: each macroblock is 16x16
/// pixels in rows (1 KiB), macroblocks go down each column, then on to the
/// next column. At most `mb_count` macroblocks are written.
pub fn write_picture(mem: &mut dyn GuestMem, pic: &m2v::Picture, buf: u32, mb_count: u32) {
    let rgba = to_macroblocks(pic);
    let n = (rgba.len() / 1024).min(mb_count as usize);
    mem.write_bytes(buf, &rgba[..n * 1024]);
}

/// `pic` as RGBA32 macroblocks (see [`write_picture`]).
pub fn to_macroblocks(pic: &m2v::Picture) -> Vec<u8> {
    let (w, h) = (pic.width as usize, pic.height as usize);
    let (mbw, mbh) = (w.div_ceil(16), h.div_ceil(16));
    let (cw, ch) = (pic.chroma_width() as usize, pic.chroma_height() as usize);
    let (sx, sy) = (if cw < w { 2 } else { 1 }, if ch < h { 2 } else { 1 });
    let mut out = vec![0u8; mbw * mbh * 1024];
    let mut o = 0;
    for mx in 0..mbw {
        for my in 0..mbh {
            for y in 0..16 {
                let py = (my * 16 + y).min(h - 1);
                let cy = (py / sy).min(ch - 1);
                for x in 0..16 {
                    let px = (mx * 16 + x).min(w - 1);
                    let cx = (px / sx).min(cw - 1);
                    let (r, g, b) = ycbcr_to_rgb(
                        pic.y[py * w + px],
                        pic.cb[cy * cw + cx],
                        pic.cr[cy * cw + cx],
                    );
                    out[o..o + 4].copy_from_slice(&[r, g, b, 0x80]);
                    o += 4;
                }
            }
        }
    }
    out
}

/// ITU-R BT.601 studio-range YCbCr to full-range RGB (what the IPU's CSC
/// does).
pub fn ycbcr_to_rgb(y: u8, cb: u8, cr: u8) -> (u8, u8, u8) {
    let y = (i32::from(y) - 16) * 298;
    let cb = i32::from(cb) - 128;
    let cr = i32::from(cr) - 128;
    let c = |v: i32| ((v + 128) >> 8).clamp(0, 255) as u8;
    (
        c(y + 409 * cr),
        c(y - 100 * cb - 208 * cr),
        c(y + 516 * cb),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_picture_fields_follow_the_upload_address() {
        // 32x64 picture: 2x4 macroblocks, fields of 2 macroblock rows.
        let (w, h) = (32u32, 64u32);
        let y: Vec<u8> = (0..w * h).map(|i| (i / w) as u8).collect();
        let c: Vec<u8> = (0..(w / 2) * (h / 2)).map(|i| (i / (w / 2)) as u8).collect();
        let p = HostPicture { buf: 0x1000, mb: [2, 4], width: w, height: h, chroma: [w / 2, h / 2], y, cb: c.clone(), cr: c, number: 1, movie: None };
        let (half, f) = p.field_at(0x1000).unwrap();
        assert_eq!((half, f.height, f.y[0], f.cb[0]), (0, 32, 0, 0));
        // Half a column further down: the bottom field.
        let (half, f) = p.field_at(0x1000 + 2 * 0x400).unwrap();
        assert_eq!((half, f.height, f.y[0], f.cb[0], f.chroma), (1, 32, 32, 16, [16, 16]));
        assert!(p.field_at(0x1000 + 8 * 0x400).is_none());
    }

    #[test]
    fn movies_are_known_by_their_first_video_bytes() {
        // Two PES packets of video (stream 0xe0) in a pack-less stream.
        let es: Vec<u8> = (0..KEY_BYTES as u32 + 100).map(|i| (i * 7) as u8).collect();
        let mut pss = Vec::new();
        for part in es.chunks(3000) {
            pss.extend_from_slice(&[0, 0, 1, 0xe0]);
            pss.extend_from_slice(&((part.len() + 3) as u16).to_be_bytes());
            pss.extend_from_slice(&[0x80, 0, 0]);
            pss.extend_from_slice(part);
        }
        assert_eq!(pss_key(&pss), Some(movie_key(&es)));
        assert_eq!(pss_key(&pss[..2000]), None);
    }

    #[test]
    fn pack_and_pes_parse() {
        let mut b = vec![0, 0, 1, 0xba, 0x44, 0, 4, 0, 4, 1, 0, 0xc0, 0xef, 0xf8];
        b.extend([0, 0, 1, 0xe0, 0, 8, 0x81, 0x80, 5, 0x21, 0, 1, 0, 1]);
        b.extend([0, 0, 1, 0xb9]);
        assert_eq!(next_packet(&b), Packet::Skip(14));
        match next_packet(&b[14..]) {
            Packet::Pes { len, stream_id, payload, pts, .. } => {
                assert_eq!((len, stream_id, payload, pts), (14, 0xe0, 14, 0));
            }
            p => panic!("{p:?}"),
        }
        assert_eq!(next_packet(&b[28..]), Packet::End);
        assert_eq!(next_packet(&b[..20]), Packet::Skip(14));
        assert_eq!(next_packet(&b[14..20]), Packet::Incomplete);
    }

    #[test]
    fn colour_conversion() {
        assert_eq!(ycbcr_to_rgb(16, 128, 128), (0, 0, 0));
        assert_eq!(ycbcr_to_rgb(235, 128, 128), (255, 255, 255));
    }
}
