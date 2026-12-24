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

use crate::items::{Item, MeshKey, ModelMesh, StageMesh};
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
    /// The capture's frame number: `Owner::frame` and `Command::Native`'s
    /// `frame` name this frame by it.
    pub frame: u64,
    /// The camera jumped (cut, area load): upscalers and frame generation
    /// must drop their history.
    pub camera_cut: bool,
    /// The views to draw the scene from. Empty means one view, the game's
    /// own camera (a flat screen). VR adds one per eye; see [`RenderView`].
    pub views: Vec<RenderView>,
    /// Meshes first seen this frame.
    pub uploads: Vec<(MeshKey, ModelMesh)>,
    /// Items in hook order; `Anchor(i)` is `entries[i]`.
    pub entries: Vec<Entry>,
    /// Level-geometry meshes first seen this frame.
    #[serde(default)]
    pub stage_uploads: Vec<(MeshKey, StageMesh)>,
    /// Textures that come from no game upload (the detailed crowd's), drawn
    /// as `TexRef::Native(id)`; the renderer keeps them once sent. Sent
    /// again now and then, so a replay starting mid-way has them.
    #[serde(default)]
    pub textures: Vec<std::sync::Arc<crate::crowd::Texture>>,
    /// Meshes (model or level, by key) that neither this frame nor any
    /// later one draws: the renderer frees them once every frame before
    /// this one is done (frames reach it ahead of drawing, so a key
    /// dropped at once could still be drawn by an older frame).
    #[serde(default)]
    pub forget: Vec<MeshKey>,
    /// The game's light sources (fires, torches, sun, moon), read from RAM
    /// for the renderer's dynamic lights; empty when that is off.
    #[serde(default)]
    pub lights: crate::lights::SceneLights,
    /// The number of the area being played.
    #[serde(default)]
    pub area: u16,
    /// Whether player 1 stands under a roof or ceiling (`None`: not known),
    /// for the wet ground while neither sky nor ceiling is in view.
    #[serde(default)]
    pub roof: Option<bool>,
    /// Blood on characters' skin (F1 > Display > Blood on skin): per model
    /// instance (`ModelSet::instance`), 0..1 by damage taken; empty when
    /// that is off.
    #[serde(default)]
    pub blood: Vec<(u32, f32)>,
    /// The sand blowing through the arenas (`crate::smoke::SandPuff`), all
    /// of it: the game draws only what lies well inside the picture.
    #[serde(default)]
    pub sand: Vec<crate::smoke::SandPuff>,
    /// The detailed crowd's ray-tracing stand-ins (shared canned poses);
    /// empty when the crowd is off.
    #[serde(default)]
    pub crowd_rt: crate::crowd::RtCrowd,
    /// The game's textures as loaded when this frame was captured
    /// (`textab`): native items look their `TEX0` up here before falling
    /// back to the GS path. `None` with the table off.
    #[serde(skip)]
    pub tex_table: Option<std::sync::Arc<crate::textab::Table>>,
    /// Levels', characters' and shadows' textures that `tex_table` holds
    /// were not taken from PS2 memory for this frame (`declared`): the
    /// table serves them even if it was switched off since.
    #[serde(skip)]
    pub table_only: bool,
    /// What the game set its depth of field, focus blur and mist to
    /// (`areafx`), for the modern versions of them.
    #[serde(skip)]
    pub area_fx: crate::areafx::AreaFx,
}

/// One view of the scene. The game's camera stays the logic camera; a view
/// moves the render camera from it (first-person mode, a VR eye) and may
/// replace the projection (a headset's per-eye frustum). Native items stay
/// in world space, so any number of views can draw the same items.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct RenderView {
    /// Applied after the game's world-to-camera transform: the eye's offset
    /// and rotation from the game camera (identity for a flat screen).
    pub eye_from_camera: crate::items::Mat4,
    /// The eye's projection, replacing the game's; `None` keeps it.
    pub projection: Option<crate::items::Mat4>,
    /// Sub-pixel jitter for temporal upscaling, per view.
    pub jitter: [f32; 2],
}

impl Default for RenderView {
    fn default() -> Self {
        let mut m = [[0.0; 4]; 4];
        for (i, row) in m.iter_mut().enumerate() {
            row[i] = 1.0;
        }
        RenderView { eye_from_camera: m, projection: None, jitter: [0.0; 2] }
    }
}

impl NativeFrame {
    /// The views to draw: the frame's own, or the one flat view.
    pub fn views(&self) -> Vec<RenderView> {
        if self.views.is_empty() {
            vec![RenderView::default()]
        } else {
            self.views.clone()
        }
    }

    pub fn push(&mut self, system: System, hook: u32, item: Item) -> Anchor {
        self.entries.push(Entry { system, hook, item });
        Anchor(self.entries.len() as u32 - 1)
    }

    pub fn get(&self, a: Anchor) -> Option<&Entry> {
        self.entries.get(a.0 as usize)
    }
}

pub const MAGIC: &[u8; 8] = b"SORNAT1\0";

/// Whether producers may hand the renderer `NativeFrame::forget` lists and
/// so give every rebuilt mesh a fresh key. `SOR_MESH_FORGET=0` turns it off:
/// the renderer then keeps every mesh and producers go back to reusing a
/// small ring of keys (bounded memory, the old way).
pub fn mesh_forget() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| !std::env::var("SOR_MESH_FORGET").is_ok_and(|v| v.trim() == "0"))
}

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
            Item::Sprites(SpriteBatch { layer: Layer::Ui, sprites: vec![Sprite::default()], tex_size: [0, 0], material: Material::default(), target }),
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
