//! A minimal 16-bit stereo WAV writer (headless checks).

use std::fs::File;
use std::io::{Seek, SeekFrom, Write};
use std::path::Path;

use crate::out::RATE;

pub struct WavWriter {
    file: File,
    frames: u32,
}

impl WavWriter {
    pub fn create(path: impl AsRef<Path>) -> std::io::Result<Self> {
        let mut w = WavWriter {
            file: File::create(path)?,
            frames: 0,
        };
        w.header()?;
        Ok(w)
    }

    fn header(&mut self) -> std::io::Result<()> {
        let data = self.frames * 4;
        let mut h = Vec::with_capacity(44);
        h.extend_from_slice(b"RIFF");
        h.extend_from_slice(&(36 + data).to_le_bytes());
        h.extend_from_slice(b"WAVEfmt ");
        h.extend_from_slice(&16u32.to_le_bytes());
        h.extend_from_slice(&1u16.to_le_bytes());
        h.extend_from_slice(&2u16.to_le_bytes());
        h.extend_from_slice(&RATE.to_le_bytes());
        h.extend_from_slice(&(RATE * 4).to_le_bytes());
        h.extend_from_slice(&4u16.to_le_bytes());
        h.extend_from_slice(&16u16.to_le_bytes());
        h.extend_from_slice(b"data");
        h.extend_from_slice(&data.to_le_bytes());
        self.file.seek(SeekFrom::Start(0))?;
        self.file.write_all(&h)?;
        self.file.seek(SeekFrom::End(0))?;
        Ok(())
    }

    /// Appends frames and keeps the header's sizes current.
    pub fn write(&mut self, frames: &[[i16; 2]]) {
        let bytes: Vec<u8> = frames.iter().flat_map(|f| [f[0].to_le_bytes(), f[1].to_le_bytes()]).flatten().collect();
        if self.file.write_all(&bytes).is_ok() {
            self.frames += frames.len() as u32;
            let _ = self.header();
        }
    }
}
