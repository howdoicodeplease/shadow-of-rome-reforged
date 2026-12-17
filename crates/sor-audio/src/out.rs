//! The hand-over from the sim to the host's audio device.
//!
//! The sim side pushes 48 kHz stereo frames once per tick; the device
//! callback pulls them, normally through [`crate::Player`], which stretches
//! playback to ride out frame-rate dips. Past [`AudioOut::MAX_LATENCY`] the
//! oldest frames are dropped, so sound never drifts far behind the picture.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

/// Output sample rate.
pub const RATE: u32 = 48_000;

#[derive(Debug, Default)]
struct Inner {
    frames: VecDeque<[i16; 2]>,
    /// Frames pushed in all (for tests and logs).
    pushed: u64,
    /// The device has started pulling.
    started: bool,
    /// Pushes are dropped (ticks run ahead of real time, see
    /// [`AudioOut::set_discard`]).
    discard: bool,
}

/// A shared queue of stereo frames. Clones share the queue.
#[derive(Debug, Clone, Default)]
pub struct AudioOut(Arc<Mutex<Inner>>);

impl AudioOut {
    /// The most frames kept queued (half a second; [`crate::Player`]
    /// normally keeps far less).
    pub const MAX_LATENCY: usize = (RATE / 2) as usize;

    pub fn new() -> Self {
        Self::default()
    }

    /// Queues frames from the sim. Before a device has started pulling,
    /// nothing is kept (a headless run never fills memory).
    pub fn push(&self, frames: &[[i16; 2]]) {
        let Ok(mut q) = self.0.lock() else { return };
        q.pushed += frames.len() as u64;
        if !q.started || q.discard {
            return;
        }
        q.frames.extend(frames.iter().copied());
        let excess = q.frames.len().saturating_sub(Self::MAX_LATENCY);
        q.frames.drain(..excess);
    }

    /// While on, frames from the sim are not queued: for ticks the PC runs
    /// faster than real time (fast area transitions), whose sound would
    /// otherwise pile up and play late.
    pub fn set_discard(&self, on: bool) {
        if let Ok(mut q) = self.0.lock() {
            q.discard = on;
        }
    }

    /// Fills `out` (interleaved stereo) for the device; silence when empty.
    pub fn pull(&self, out: &mut [[i16; 2]]) {
        let Ok(mut q) = self.0.lock() else {
            out.fill([0, 0]);
            return;
        };
        q.started = true;
        for o in out.iter_mut() {
            *o = q.frames.pop_front().unwrap_or([0, 0]);
        }
    }

    /// Moves every queued frame to the end of `dst`, as -1..1 floats.
    pub fn drain_into(&self, dst: &mut Vec<[f32; 2]>) {
        let Ok(mut q) = self.0.lock() else { return };
        q.started = true;
        dst.extend(q.frames.drain(..).map(|s| [f32::from(s[0]) / 32768.0, f32::from(s[1]) / 32768.0]));
    }

    /// Frames queued now.
    pub fn queued(&self) -> usize {
        self.0.lock().map(|q| q.frames.len()).unwrap_or(0)
    }

    /// Frames pushed since creation.
    pub fn pushed(&self) -> u64 {
        self.0.lock().map(|q| q.pushed).unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_kept_until_pulled() {
        let o = AudioOut::new();
        o.push(&[[1, 1]; 10]);
        assert_eq!(o.queued(), 0);
        let mut b = [[9, 9]; 2];
        o.pull(&mut b);
        assert_eq!(b, [[0, 0]; 2]);
        o.push(&[[1, 2], [3, 4]]);
        let mut b = [[0, 0]; 3];
        o.pull(&mut b);
        assert_eq!(b, [[1, 2], [3, 4], [0, 0]]);
    }

    #[test]
    fn latency_is_bounded() {
        let o = AudioOut::new();
        o.pull(&mut []);
        o.push(&vec![[0, 0]; AudioOut::MAX_LATENCY * 3]);
        assert_eq!(o.queued(), AudioOut::MAX_LATENCY);
    }
}
