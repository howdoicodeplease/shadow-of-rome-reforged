//! Keeps the PC's sound smooth when the game runs below 60 frames a second.
//!
//! The sim mixes a fixed 800 frames per game frame, so at 52 fps it only
//! supplies 52/60 of what the device plays. Instead of letting the device
//! run dry (gaps and clicks), [`Player`] plays the queue back slower or
//! faster without changing pitch (WSOLA time-stretch), steering the queue
//! towards [`Player::TARGET`]. When the game stalls outright (loading) the
//! sound fades out and comes back with a fade-in once enough is queued.
//!
//! This sits entirely on the host side of [`AudioOut`]: the sim's audio
//! state, and so the game, is untouched.

use crate::out::AudioOut;

/// Grain length in frames (about 21 ms at 48 kHz).
const N: usize = 1024;
/// Output hop: grains overlap by half.
const HS: usize = N / 2;
/// How far either side of the nominal position the search may move a grain.
const SEEK: usize = 384;

/// Plays an [`AudioOut`] queue for the device, time-stretched to ride out
/// frame-rate dips.
#[derive(Debug)]
pub struct Player {
    out: AudioOut,
    /// Pulled, not yet consumed input (float stereo).
    buf: Vec<[f32; 2]>,
    /// Where the next grain would ideally start, in `buf`.
    nominal: f64,
    /// Start of the last grain in `buf` (its natural continuation is
    /// `prev + HS`); `None` after a gap, when the next grain fades in.
    prev: Option<usize>,
    /// Second half of the last windowed grain, still to be added.
    tail: Vec<[f32; 2]>,
    /// Finished output frames and the read position in them.
    block: Vec<[f32; 2]>,
    at: usize,
    /// Smoothed queue level in frames.
    level: f64,
    /// Waiting for the queue to refill after running dry.
    buffering: bool,
    /// Smoothed ratio of sound arriving to sound played (1 at full
    /// speed, 0.85 at 51 fps).
    rate: f64,
    /// The queue is far enough off target that playback is being stretched
    /// (with hysteresis, so a full-speed game is not stretched at all).
    stretching: bool,
    window: Vec<f32>,
}

impl Player {
    /// Queue level aimed for (about 70 ms).
    pub const TARGET: usize = 3_400;
    /// Above this the oldest sound is skipped outright (about 400 ms).
    pub const MAX: usize = 19_200;

    pub fn new(out: AudioOut) -> Self {
        // Periodic Hann: two half-overlapped windows add up to exactly 1.
        let window = (0..N)
            .map(|i| {
                let x = std::f64::consts::PI * i as f64 / N as f64;
                (x.sin() * x.sin()) as f32
            })
            .collect();
        Player {
            out,
            buf: Vec::new(),
            nominal: 0.0,
            prev: None,
            tail: vec![[0.0; 2]; HS],
            block: Vec::new(),
            at: 0,
            level: 0.0,
            buffering: true,
            stretching: false,
            rate: 1.0,
            window,
        }
    }

    /// The next output frame, in -1..1.
    pub fn next_frame(&mut self) -> [f32; 2] {
        if self.at >= self.block.len() {
            self.hop();
            self.at = 0;
        }
        let f = self.block[self.at];
        self.at += 1;
        f
    }

    /// Frames waiting to be played (queue plus pulled input).
    #[cfg(test)]
    fn queued(&self) -> usize {
        self.out.queued() + self.buf.len().saturating_sub(self.nominal as usize)
    }

    /// Takes everything queued; returns how many frames came in.
    fn pull(&mut self) -> usize {
        let before = self.buf.len();
        self.out.drain_into(&mut self.buf);
        self.buf.len() - before
    }

    /// Makes the next `HS` output frames.
    fn hop(&mut self) {
        let arrived = self.pull();
        if !self.buffering {
            self.rate += (arrived as f64 / HS as f64 - self.rate) * 0.05;
        }
        let have = self.buf.len().saturating_sub(self.nominal as usize);
        self.level += (have as f64 - self.level) * 0.1;

        if have > Self::MAX {
            // Far behind (the device stalled): skip to near the newest
            // sound; the old tail fades out while the new grain fades in.
            self.nominal = (self.buf.len() - Self::TARGET) as f64;
            self.prev = None;
            self.level = Self::TARGET as f64;
        }
        if self.buffering {
            if have < Self::TARGET {
                self.emit_gap();
                return;
            }
            self.buffering = false;
            self.stretching = false;
            self.prev = None;
            self.level = have as f64;
        }

        // Play at the rate sound is arriving, nudged towards the target
        // level. Stretching only starts when the game is clearly slow (or
        // the queue far off target) and stops once both settle, so a
        // full-speed game plays back untouched.
        let est = self.level.min(have as f64);
        let err = (est - Self::TARGET as f64) / Self::TARGET as f64;
        let off = (self.rate - 1.0).abs();
        if !self.stretching && (off > 0.03 || !(-0.4..=0.6).contains(&err)) {
            self.stretching = true;
        } else if self.stretching && off < 0.015 && err.abs() < 0.15 {
            self.stretching = false;
        }
        let tempo = if self.stretching { (self.rate * (1.0 + 0.5 * err)).clamp(0.3, 2.0) } else { 1.0 };

        let center = self.nominal.round() as usize;
        let (pos, need) = match self.prev {
            Some(p) if tempo == 1.0 => (p + HS, p + HS + N),
            Some(p) => {
                // Search what has arrived: a short queue narrows the search
                // instead of stopping the sound.
                let need = (center + N).max(p + HS + HS);
                if self.buf.len() < need {
                    (0, need)
                } else {
                    let hi = (center + SEEK).min(self.buf.len() - N);
                    (self.seek(p + HS, center.saturating_sub(SEEK), hi), need)
                }
            }
            None => (center, center + N),
        };
        if self.buf.len() < need {
            // Ran dry: let the last grain fade out and wait for a refill.
            self.buffering = true;
            self.emit_gap();
            return;
        }

        self.block.clear();
        for i in 0..HS {
            let w = self.window[i];
            let g = self.buf[pos + i];
            let t = self.tail[i];
            self.block.push([t[0] + g[0] * w, t[1] + g[1] * w]);
        }
        for i in 0..HS {
            let w = self.window[HS + i];
            let g = self.buf[pos + HS + i];
            self.tail[i] = [g[0] * w, g[1] * w];
        }
        self.prev = Some(pos);
        self.nominal = if tempo == 1.0 { (pos + HS) as f64 } else { self.nominal + HS as f64 * tempo };
        self.compact();
    }

    /// Outputs what is left of the last grain (a fade-out) and nothing new.
    fn emit_gap(&mut self) {
        self.block.clear();
        self.block.extend_from_slice(&self.tail);
        self.tail.fill([0.0; 2]);
        self.prev = None;
    }

    /// The start in `lo..=hi` whose first half-grain best continues the
    /// sound at `natural`.
    fn seek(&self, natural: usize, lo: usize, hi: usize) -> usize {
        let mono = |i: usize| self.buf[i][0] + self.buf[i][1];
        let refs: Vec<f32> = (0..HS).step_by(2).map(|k| mono(natural + k)).collect();
        let mut best = (f32::MIN, natural.clamp(lo, hi));
        for s in lo..=hi {
            let mut c = 0.0f32;
            let mut e = 1e-9f32;
            for (j, r) in refs.iter().enumerate() {
                let x = mono(s + 2 * j);
                c += r * x;
                e += x * x;
            }
            let score = c / e.sqrt();
            if score > best.0 {
                best = (score, s);
            }
        }
        best.1
    }

    /// Drops input no grain can reach any more.
    fn compact(&mut self) {
        let keep_from = self
            .prev
            .unwrap_or(usize::MAX)
            .min(self.nominal as usize)
            .saturating_sub(SEEK);
        if keep_from > 4 * N {
            self.buf.drain(..keep_from);
            self.nominal -= keep_from as f64;
            self.prev = self.prev.map(|p| p - keep_from);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(n: usize, start: usize) -> Vec<[i16; 2]> {
        (start..start + n)
            .map(|i| {
                let v = ((i as f64 * 440.0 * 2.0 * std::f64::consts::PI / 48_000.0).sin() * 8000.0) as i16;
                [v, v]
            })
            .collect()
    }

    /// At full speed the output is the input, delayed, sample for sample.
    #[test]
    fn full_speed_is_transparent() {
        let out = AudioOut::new();
        let mut p = Player::new(out.clone());
        p.next_frame();
        let mut fed = 0;
        let mut got = Vec::new();
        for _ in 0..300 {
            let t = tone(800, fed);
            out.push(&t);
            fed += 800;
            for _ in 0..800 {
                got.push(p.next_frame());
            }
        }
        // Past the first grain's fade-in, the output is the input shifted
        // by a fixed delay.
        let src = tone(fed, 0);
        let first = got.iter().position(|f| f[0] != 0.0).unwrap();
        let from = first + 2 * N;
        let lag = (0..4 * N)
            .find(|&d| {
                (0..64).all(|k| (got[from + k][0] - f32::from(src[from + k - d][0]) / 32768.0).abs() < 1e-4)
            })
            .expect("no fixed delay");
        let mut worst = 0.0f32;
        for k in from..from + 100_000 {
            worst = worst.max((got[k][0] - f32::from(src[k - lag][0]) / 32768.0).abs());
        }
        assert!(worst < 1e-4, "worst {worst} lag {lag}");
    }

    /// At 50 fps the device never runs dry once playing.
    #[test]
    fn slow_game_does_not_gap() {
        let out = AudioOut::new();
        let mut p = Player::new(out.clone());
        p.next_frame();
        let mut fed = 0;
        let mut got = Vec::new();
        // 50 game frames of 800 frames each per 48 000 device frames.
        for _ in 0..500 {
            out.push(&tone(800, fed));
            fed += 800;
            for _ in 0..960 {
                got.push(p.next_frame());
            }
        }
        let start = got.iter().position(|f| f[0] != 0.0).unwrap();
        let run = &got[start + 48_000..];
        // Never a run of 64 silent frames (a 440 Hz tone crosses 0 briefly).
        let mut zeros = 0;
        for (i, f) in run.iter().enumerate() {
            zeros = if f[0].abs() < 1e-3 { zeros + 1 } else { 0 };
            assert!(zeros < 64, "gap at {i} level {} queued {}", p.level, p.queued());
        }
        assert!(p.queued() < Player::MAX);
    }

    /// A stall fades out, then playback resumes.
    #[test]
    fn stall_then_resume() {
        let out = AudioOut::new();
        let mut p = Player::new(out.clone());
        p.next_frame();
        out.push(&tone(8_000, 0));
        for _ in 0..20_000 {
            let f = p.next_frame();
            assert!(f[0].abs() <= 0.26);
        }
        out.push(&tone(8_000, 0));
        let heard = (0..10_000).map(|_| p.next_frame()).filter(|f| f[0].abs() > 0.1).count();
        assert!(heard > 1_000);
    }
}
