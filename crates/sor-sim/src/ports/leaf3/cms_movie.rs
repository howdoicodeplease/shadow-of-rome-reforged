//! `cms_movie`: FMV stream control (`CMS_MOVIE_STREAM`).

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// Per-stream BGM state table (12-byte records), `_data_5248c0`.
const BGM_STREAMS: u32 = 0x5248c0;

/// `CmsMpegBackGround(sceMpeg*, sceMpegCbData*, CMS_MOVIE_STREAM*)` at
/// 0x30edd0: the MPEG background callback, which does nothing.
pub fn cms_mpeg_back_ground(_g: &mut dyn Guest, _mpeg: u32, _cb: u32, _stream: u32) {}

pub fn cms_mpeg_back_ground_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    cms_mpeg_back_ground(g, i[0] as u32, i[1] as u32, i[2] as u32);
    (0, Ps2F32::ZERO)
}

/// `Cms_MovieBgmPlayCheck(CMS_MOVIE_STREAM*)` at 0x30fd30.
///
/// Returns -1 when the stream's BGM record state is 1 (playing), else 0.
pub fn cms_movie_bgm_play_check(g: &mut dyn Guest, stream: u32) -> i32 {
    let id = g.read_u8(stream.wrapping_add(8)) as u32;
    let state = g.read_u32(BGM_STREAMS.wrapping_add(id * 12));
    -((state == 1) as i32)
}

pub fn cms_movie_bgm_play_check_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = cms_movie_bgm_play_check(g, i[0] as u32);
    (r as i64 as u64, Ps2F32::ZERO)
}

/// `Cms_MoviePlayCheck(CMS_MOVIE_STREAM*)` at 0x30fd60: the stream's status
/// flags (+0xa).
pub fn cms_movie_play_check(g: &mut dyn Guest, stream: u32) -> i32 {
    g.read_u16(stream.wrapping_add(10)) as i32
}

pub fn cms_movie_play_check_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = cms_movie_play_check(g, i[0] as u32);
    (r as i64 as u64, Ps2F32::ZERO)
}

/// `Cms_MoviePlay(CMS_MOVIE_STREAM*)` at 0x30fde0: sets the play request
/// flag (bit 2 of the status flags).
pub fn cms_movie_play(g: &mut dyn Guest, stream: u32) {
    let flags = g.read_u16(stream.wrapping_add(10));
    g.write_u16(stream.wrapping_add(10), flags | 4);
}

pub fn cms_movie_play_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    cms_movie_play(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}

/// `Cms_MoviePreloadEndCheck(CMS_MOVIE_STREAM*)` at 0x30fdf0: nonzero (2)
/// once the preload has finished (bit 1 of the status flags).
pub fn cms_movie_preload_end_check(g: &mut dyn Guest, stream: u32) -> i32 {
    (g.read_u8(stream.wrapping_add(10)) & 2) as i32
}

pub fn cms_movie_preload_end_check_run(
    g: &mut dyn Guest,
    i: &[u64],
    _: &[Ps2F32],
) -> (u64, Ps2F32) {
    let r = cms_movie_preload_end_check(g, i[0] as u32);
    (r as i64 as u64, Ps2F32::ZERO)
}

/// `Cms_MoviePreloadFileID(CMS_MOVIE_STREAM*, int, unsigned char)` at
/// 0x30fe00.
///
/// Requests a preload of file `file_id` (+0x24) in `mode` (+0x10): sets the
/// request byte (+0xc) and resets the status flags to 1.
pub fn cms_movie_preload_file_id(g: &mut dyn Guest, stream: u32, file_id: i32, mode: u8) {
    g.write_u8(stream.wrapping_add(16), mode);
    g.write_u32(stream.wrapping_add(36), file_id as u32);
    g.write_u8(stream.wrapping_add(12), 1);
    g.write_u16(stream.wrapping_add(10), 1);
}

pub fn cms_movie_preload_file_id_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    cms_movie_preload_file_id(g, i[0] as u32, i[1] as i32, i[2] as u8);
    (0, Ps2F32::ZERO)
}
