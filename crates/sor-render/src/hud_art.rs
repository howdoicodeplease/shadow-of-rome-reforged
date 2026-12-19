//! The life-bar frame drawn in code (`sor_hudart`): the HUD sheet the game
//! draws its life bar from is swapped for an 8x copy whose life-bar pieces
//! are vector art, so the frame stays sharp at any resolution. The game
//! still places every piece. PC option (`Settings::hud_art`, the Modern
//! HUD style); off draws the sheet as the PS2 did.

use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;

use sor_gs::tex::{Texture, TextureReplacer};

use crate::font::HiRes;

/// Pixels of the copy per sheet texel.
pub const SCALE: u32 = sor_hudart::SCALE;

enum Entry {
    /// Not the life-bar sheet.
    No,
    /// Being made on a worker thread (about a third of a second); the
    /// game's own sheet is drawn meanwhile.
    Making(Receiver<Arc<HiRes>>),
    Ready(Arc<HiRes>),
}

#[derive(Default)]
pub struct HudArt {
    /// Sheet content id -> its copy.
    cache: HashMap<u64, Entry>,
}

impl HudArt {
    /// The copy for `t` if it is the life-bar sheet and its copy is made.
    /// A texture pack's copy of the sheet (`packs`) is used for the parts
    /// not redrawn.
    pub fn hires(&mut self, t: &Texture, packs: Option<&mut Box<dyn TextureReplacer>>) -> Option<Arc<HiRes>> {
        if t.width != sor_hudart::SHEET || t.height != sor_hudart::SHEET {
            return None;
        }
        if let Some(e) = self.cache.get_mut(&t.id) {
            return match e {
                Entry::No => None,
                Entry::Ready(h) => Some(h.clone()),
                Entry::Making(rx) => {
                    let h = rx.try_recv().ok()?;
                    *e = Entry::Ready(h.clone());
                    Some(h)
                }
            };
        }
        if self.cache.len() > 32 {
            self.cache.clear();
        }
        if !sor_hudart::is_life_sheet(t.width, t.height, &t.texels) {
            self.cache.insert(t.id, Entry::No);
            return None;
        }
        let (pack, pending) = match packs {
            Some(p) => {
                let r = p.replace(t);
                let pending = r.is_none() && p.pending(t.id);
                (r, pending)
            }
            None => (None, false),
        };
        if pending {
            // The pack's sheet is still being read: ask again next frame.
            return None;
        }
        let texels = t.texels.clone();
        let id = t.id ^ 0x6875_6461_7274_2131;
        let (tx, rx) = channel();
        let made = std::thread::Builder::new().name("hud art".into()).spawn(move || {
            let base = pack.as_ref().map(|p| (p.width, p.height, p.texels.as_slice()));
            let n = sor_hudart::SHEET * SCALE;
            let _ = tx.send(Arc::new(HiRes { id, width: n, height: n, texels: sor_hudart::hires_sheet(&texels, base) }));
        });
        self.cache.insert(t.id, if made.is_ok() { Entry::Making(rx) } else { Entry::No });
        None
    }
}
