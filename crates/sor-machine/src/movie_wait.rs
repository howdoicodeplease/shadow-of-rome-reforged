//! The movie player's wait for data, with time passing in it.
//!
//! `CmsMpegNodata` (0x30ede0) runs the disc streams over and over until the
//! next half of the movie's buffer is full. On the PS2 the VBlank and the
//! sound processor go on meanwhile. Here time only moves once every guest
//! thread waits, and this loop never does, so data that needed a VBlank to
//! come never came: the game stopped for good, with no error. Its calls
//! also clear the count that finds such loops ([`Ctx::note_read`]), so it
//! is found here by its rounds.

use sor_sim::guest::Guest;

use crate::{Ctx, Machine};

/// `CmsMpegNodata(mpeg, data, stream)`.
pub(crate) const NO_DATA: u32 = 0x0030_ede0;
/// `WaitSema`, the first call of each round (nothing is held before it).
pub(crate) const WAIT_SEMA: u32 = 0x0010_ed20;

/// Rounds before the first VBlank. A wait that ends by itself takes far
/// fewer, so nothing changes for it.
const ROUNDS: u32 = 1000;
/// Rounds in each VBlank after that.
const ROUNDS_AGAIN: u32 = 20;
/// VBlanks with no data before the movie is ended (10 s): a file cut short
/// or one that can't be read must not keep the game.
const GIVE_UP: u32 = 600;

/// `CMS_MOVIE_STREAM::CmsStrStatus`, and its bit for a stream to stop.
const STATUS: u32 = 0xa;
const STOP: u16 = 16;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Waited {
    rounds: u32,
    vblanks: u32,
}

#[derive(Debug, PartialEq)]
enum Next {
    Again,
    VBlank,
    Stop,
}

impl Waited {
    fn round(&mut self) -> Next {
        self.rounds += 1;
        if self.rounds <= if self.vblanks == 0 { ROUNDS } else { ROUNDS_AGAIN } {
            return Next::Again;
        }
        self.rounds = 0;
        self.vblanks += 1;
        if self.vblanks > GIVE_UP { Next::Stop } else { Next::VBlank }
    }
}

impl Ctx<'_> {
    /// At each `WaitSema`: a round of the movie player's wait, when it is
    /// the one calling.
    #[inline]
    pub(crate) fn movie_wait(&mut self) {
        if self.in_handler == 0 && self.trial.is_none() {
            if let Some(&(NO_DATA, args)) = self.stack.last() {
                self.movie_wait_round(args.int[2] as u32);
            }
        }
    }

    #[cold]
    fn movie_wait_round(&mut self, stream: u32) {
        let m: &mut Machine = self.m();
        let next = m.movie_wait.round();
        let first = m.movie_wait.vblanks == 1;
        match next {
            Next::Again => {}
            Next::VBlank => {
                if first {
                    m.log.push("[movie] no data yet: waiting, with the game's clock going on\n".into());
                }
                self.spin_park();
            }
            Next::Stop => {
                m.log.push("[movie] no data for 10 s: the movie is ended\n".into());
                let s = self.read_u16(stream.wrapping_add(STATUS));
                self.write_u16(stream.wrapping_add(STATUS), s | STOP);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_wait_gets_vblanks_and_then_an_end() {
        let mut w = Waited::default();
        assert!((0..ROUNDS).all(|_| w.round() == Next::Again));
        for _ in 0..GIVE_UP {
            assert_eq!(w.round(), Next::VBlank);
            assert!((0..ROUNDS_AGAIN).all(|_| w.round() == Next::Again));
        }
        assert_eq!(w.round(), Next::Stop);
    }
}
