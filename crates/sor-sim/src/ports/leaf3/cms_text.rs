//! `cms_text`: movie text helpers.

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// `Cms_MovieGetFrame` at 0x30edc0.
///
/// Returns the current frame counter of a movie (+0x124). The original
/// loads the whole word into `$v0`.
pub fn cms_movie_get_frame(g: &mut dyn Guest, movie: u32) -> u32 {
    g.read_u32(movie.wrapping_add(292))
}

pub fn cms_movie_get_frame_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    let r = cms_movie_get_frame(g, i[0] as u32);
    (r as i32 as i64 as u64, Ps2F32::ZERO)
}
