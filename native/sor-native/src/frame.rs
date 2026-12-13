//! One frame of native items, and its recording format.
//!
//! A frame's items are numbered in the order their hooks ran; that number is
//! the [`Anchor`] the front end puts in the command stream where the item's
//! packets were. Meshes are sent once (`uploads`) and referenced by key.
//!
//! Recording (`SOR_NATIVE_RECORD=<path>`, next to `SOR_GFX_RECORD`) writes
//! `b"SORNAT1\0"` and then one length-prefixed postcard record per frame, so
//! a run can be replayed through the native backend away from the game, in
//! step with the `SORGFX1` recording of the same run (frame N of one is
//! frame N of the other: both end at the same VSync).

use std::io::{Read, Write};

use serde::{Deserialize, Serialize};

use crate::items::{Item, MeshKey, ModelMesh};
use crate::System;

/// An item's number within its frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Anchor(pub u32);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub system: System,
    /// Retail address of the hook that made it.
    pub hook: u32,
    pub item: Item,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct NativeFrame {
    /// VSync count since boot.
    pub vsync: u64,
    /// Meshes first seen this frame.
    pub uploads: Vec<(MeshKey, ModelMesh)>,
    /// Items in hook order; `Anchor(i)` is `entries[i]`.
    pub entries: Vec<Entry>,
}

impl NativeFrame {
    pub fn push(&mut self, system: System, hook: u32, item: Item) -> Anchor {
        self.entries.push(Entry { system, hook, item });
        Anchor(self.entries.len() as u32 - 1)
    }

    pub fn get(&self, a: Anchor) -> Option<&Entry> {
        self.entries.get(a.0 as usize)
    }
}

pub const MAGIC: &[u8; 8] = b"SORNAT1\0";

pub fn write_header(w: &mut impl Write) -> std::io::Result<()> {
    w.write_all(MAGIC)
}

pub fn write_frame(w: &mut impl Write, f: &NativeFrame) -> std::io::Result<()> {
    let bytes = postcard::to_allocvec(f).map_err(std::io::Error::other)?;
    w.write_all(&(bytes.len() as u32).to_le_bytes())?;
    w.write_all(&bytes)
}

/// Reads a whole recording.
pub fn read_all(r: &mut impl Read) -> std::io::Result<Vec<NativeFrame>> {
    let mut magic = [0u8; 8];
    r.read_exact(&mut magic)?;
    if &magic != MAGIC {
        return Err(std::io::Error::other("not a SORNAT1 recording"));
    }
    let mut out = Vec::new();
    let mut len = [0u8; 4];
    loop {
        match r.read_exact(&mut len) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
            Err(e) => return Err(e),
        }
        let mut buf = vec![0u8; u32::from_le_bytes(len) as usize];
        r.read_exact(&mut buf)?;
        out.push(postcard::from_bytes(&buf).map_err(std::io::Error::other)?);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::items::*;

    #[test]
    fn round_trip() {
        let mut f = NativeFrame { vsync: 42, ..Default::default() };
        let key = MeshKey { addr: 0x80_0000, generation: 1 };
        f.uploads.push((key, ModelMesh { vertices: vec![ModelVertex::default(); 3], batches: vec![3] }));
        let target = TargetKey { fbp: 0, fbw: 10, psm: 0, zbuf: Some((0x96, 1)) };
        let a = f.push(
            System::Hud,
            0x137850,
            Item::Sprites(SpriteBatch { sprites: vec![Sprite::default()], tex_size: [0, 0], material: Material::default(), target }),
        );
        assert_eq!(a, Anchor(0));
        let mut buf = Vec::new();
        write_header(&mut buf).unwrap();
        write_frame(&mut buf, &f).unwrap();
        write_frame(&mut buf, &f).unwrap();
        let back = read_all(&mut buf.as_slice()).unwrap();
        assert_eq!(back, vec![f.clone(), f]);
    }
}
