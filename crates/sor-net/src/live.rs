//! Pictures between two game steps while playing online ([`sor_machine::live`]).
//!
//! Every PC runs the same 60 steps a second, each with the inputs all of
//! them agree on. A picture between step `n` and the next is a trial run on
//! this PC alone and undone, so it changes nothing the others see: not the
//! steps, not what is sent, not what is kept for going back.
//!
//! The trial gets the inputs step `n + 1` will be played with, as far as
//! this PC can know: its own player's are certain (they were sent
//! [`crate::session::NetGame`]'s input delay ago and wait in the session),
//! the others' are the last ones known, which is also what the session
//! guesses. Not the pad as it is right now: the step would then play
//! something else than the picture showed, and the player would jump back
//! every 60th. So online a press shows after the input delay, as before,
//! but everything moves at the picture rate.

use std::collections::BTreeMap;
use std::fmt::Debug;
use std::hash::Hash;

use sor_machine::live::{Poses, Scope, Stats};
use sor_machine::Boot;

use crate::input::{apply, NetInput};
use crate::session::{away_mask, NetGame};

/// This PC's own inputs, by the frame they will be played in.
#[derive(Default)]
pub(crate) struct Queued {
    /// Player slot, frame -> input. A frame without one (the input delay
    /// grew) repeats the one before, as the session does.
    by_player: BTreeMap<usize, BTreeMap<i32, NetInput>>,
}

impl Queued {
    /// `input` was handed over while frame `now` is next, to be played
    /// `delay` frames later. The session drops one for a frame that
    /// already has an input (the delay shrank).
    pub fn sent(&mut self, player: usize, now: i32, delay: usize, input: NetInput) {
        let q = self.by_player.entry(player).or_default();
        let at = now + delay as i32;
        if q.last_key_value().is_none_or(|(&f, _)| at > f) {
            q.insert(at, input);
        }
        // Older than `now`: only the newest of them is still of use.
        while q.len() > 1 && q.keys().nth(1).is_some_and(|&f| f <= now) {
            q.pop_first();
        }
    }

    /// What `player` does in frame `f` (`None`: not a player of this PC).
    pub fn at(&self, player: usize, f: i32) -> Option<NetInput> {
        let q = self.by_player.get(&player)?;
        // Before the first input arrives the session plays a blank one.
        Some(q.range(..=f).next_back().map_or_else(NetInput::default, |(_, i)| *i))
    }
}

impl<A> NetGame<A>
where
    A: Clone + PartialEq + Eq + Hash + Send + Sync + Debug + 'static,
{
    /// The inputs the next step will be played with, as far as known here.
    /// `None` before the first step.
    pub fn next_inputs(&self) -> Option<Vec<Option<NetInput>>> {
        let f = self.sess.current_frame();
        let last = self.last_played()?;
        Some(last.iter().enumerate().map(|(k, l)| if l.is_none() { None } else { self.queued.at(k, f).or(*l) }).collect())
    }

    /// Where everything is heading in the step after the last one played
    /// ([`Boot::live_with`]). `None` outside play, before the first step,
    /// and while the session waits for everyone (a load, a movie).
    pub fn live(&self, boot: &mut Boot, scope: Scope) -> Option<(Poses, Stats)> {
        if !self.running() {
            return None;
        }
        let inputs = self.next_inputs()?;
        let away = away_mask(&inputs);
        let coop = self.coop.clone();
        let parry = sor_machine::parry::global().session();
        let r = boot.live_with(scope, &mut |m| {
            apply(m, &inputs);
            // A pick, a skipped scene: the step's business.
            m.trial_asks = [0; 4];
            m.skip_event = false;
            if let Some(h) = &coop {
                h.lock().unwrap_or_else(|e| e.into_inner()).away = away;
            }
        });
        sor_machine::parry::global().set_session(parry);
        r
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn b(buttons: u16) -> NetInput {
        NetInput { buttons, ..NetInput::default() }
    }

    #[test]
    fn own_inputs_come_back_when_they_are_played() {
        let mut q = Queued::default();
        for f in 0..100 {
            q.sent(1, f, 2, b(f as u16 + 1));
            // After this step the next one is `f + 1`.
            let want = if f + 1 < 2 { 0 } else { f as u16 };
            assert_eq!(q.at(1, f + 1).unwrap().buttons, want);
        }
        assert!(q.at(0, 5).is_none());
        assert!(q.by_player[&1].len() < 6);
    }

    #[test]
    fn a_changed_delay_repeats_and_drops_like_the_session() {
        let mut q = Queued::default();
        q.sent(0, 0, 2, b(1)); // played in 2
        q.sent(0, 1, 5, b(2)); // in 6; 3 to 5 repeat
        assert_eq!([2, 3, 5, 6].map(|f| q.at(0, f).unwrap().buttons), [1, 1, 1, 2]);
        q.sent(0, 2, 2, b(3)); // 4 has an input: dropped
        assert_eq!(q.at(0, 4).unwrap().buttons, 1);
        q.sent(0, 5, 2, b(4)); // in 7
        assert_eq!(q.at(0, 7).unwrap().buttons, 4);
    }
}
