//! Mods (see `sor-mod`): loaded from the `mods` folder next to the game
//! before boot. The texture packs wait here until the renderer exists.

use std::path::PathBuf;
use std::sync::Mutex;

use sor_gs::tex::TextureReplacer;

static TEXTURES: Mutex<Option<Box<dyn TextureReplacer>>> = Mutex::new(None);

pub fn set_textures(t: Option<Box<dyn TextureReplacer>>) {
    if let Ok(mut g) = TEXTURES.lock() {
        *g = t;
    }
}

pub fn take_textures() -> Option<Box<dyn TextureReplacer>> {
    TEXTURES.lock().ok().and_then(|mut g| g.take())
}

/// 16:9 pictures: on (`wide_art` in mods.ini) and the mods' `wide-art`
/// packs in load order. Before mods load: on, no packs.
static WIDE_ART: Mutex<Option<(bool, Vec<PathBuf>)>> = Mutex::new(None);

pub fn set_wide_art(on: bool, packs: Vec<PathBuf>) {
    if let Ok(mut g) = WIDE_ART.lock() {
        *g = Some((on, packs));
    }
}

pub fn wide_art() -> (bool, Vec<PathBuf>) {
    WIDE_ART.lock().ok().and_then(|g| g.clone()).unwrap_or((true, Vec::new()))
}
