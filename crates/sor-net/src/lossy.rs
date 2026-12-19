//! A socket wrapper that delays and drops packets on purpose (tests and
//! "how does it feel at 120 ms" checks).

use std::collections::VecDeque;
use std::hash::Hash;
use std::time::{Duration, Instant};

use ggrs::{Message, NonBlockingSocket};

/// Delay, jitter and loss applied to everything sent.
#[derive(Debug, Clone, Copy, Default)]
pub struct Conditions {
    /// One-way delay.
    pub delay: Duration,
    /// Up to this much more, at random per packet.
    pub jitter: Duration,
    /// Packets dropped, in percent.
    pub loss: u32,
}

pub struct Lossy<S, A> {
    inner: S,
    c: Conditions,
    queue: VecDeque<(Instant, A, Message)>,
    seed: u64,
}

impl<S, A> Lossy<S, A> {
    pub fn new(inner: S, c: Conditions, seed: u64) -> Self {
        Lossy { inner, c, queue: VecDeque::new(), seed: seed | 1 }
    }

    fn rand(&mut self) -> u64 {
        // xorshift: reproducible per run, no extra dependency.
        let mut x = self.seed;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.seed = x;
        x
    }
}

impl<S, A> Lossy<S, A>
where
    S: NonBlockingSocket<A>,
    A: Clone + PartialEq + Eq + Hash + Send + Sync,
{
    fn flush(&mut self) {
        let now = Instant::now();
        // Sent in due order (jitter can reorder, as real networks do).
        let mut keep = VecDeque::new();
        while let Some((due, a, m)) = self.queue.pop_front() {
            if due <= now {
                self.inner.send_to(&m, &a);
            } else {
                keep.push_back((due, a, m));
            }
        }
        self.queue = keep;
    }
}

impl<S, A> NonBlockingSocket<A> for Lossy<S, A>
where
    S: NonBlockingSocket<A>,
    A: Clone + PartialEq + Eq + Hash + Send + Sync,
{
    fn send_to(&mut self, msg: &Message, addr: &A) {
        if self.c.loss > 0 && (self.rand() % 100) < self.c.loss as u64 {
            return;
        }
        let j = self.c.jitter.as_micros() as u64;
        let extra = if j > 0 { Duration::from_micros(self.rand() % j) } else { Duration::ZERO };
        self.queue.push_back((Instant::now() + self.c.delay + extra, addr.clone(), msg.clone()));
        self.flush();
    }

    fn receive_all_messages(&mut self) -> Vec<(A, Message)> {
        self.flush();
        self.inner.receive_all_messages()
    }
}
