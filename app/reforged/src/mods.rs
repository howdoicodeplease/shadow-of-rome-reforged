//! Mods (see `sor-mod`): loaded from the `mods` folder next to the game
//! before boot. The texture packs wait here until the renderer exists.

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
