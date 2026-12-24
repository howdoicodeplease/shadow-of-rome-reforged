//! The life-bar frame drawn in code (`sor_hudart`): the HUD sheet the game
//! draws its life bar from is swapped for an 8x copy whose life-bar pieces
//! are vector art, so the frame stays sharp at any resolution. The same
//! copy holds the sheet's crisp digits and words (`hud`, with crisp text
//! on), its small pictures sharpened and its coin (`item_art`), and the
//! button icons of the device in use (`prompts`): the game's draws mix
//! them all, and a draw can only read one copy. The game
//! still places every piece. PC option (`Settings::hud_art`, the Modern
//! HUD style); off draws the sheet as the PS2 did.

use sor_fast::HashMap;
use std::sync::Arc;

use sor_gs::tex::{Texture, TextureReplacer};

use crate::font::{hud::HudSwap, HiRes, Made};
use crate::prompts::{PromptSet, PromptSwap};

/// Pixels of the copy per sheet texel.
pub const SCALE: u32 = sor_hudart::SCALE;
const _: () = assert!(SCALE == crate::font::SCALE && SCALE == crate::prompts::SCALE);

/// The life-bar sheet's copy.
struct Sheet {
    /// What the copy in `made` shows: crisp text, sharp pictures, and the icon set's id.
    shows: (bool, bool, Option<u64>),
    /// Made on a worker thread (a second or two); the previous
    /// copy, or at first the game's own sheet, is drawn meanwhile.
    made: Made<HiRes>,
    last: Option<Arc<HiRes>>,
}

#[derive(Default)]
pub struct HudArt {
    /// Sheet content id -> its copy (`None`: not the life-bar sheet).
    cache: HashMap<u64, Option<Sheet>>,
}

impl HudArt {
    /// The copy for `t` if it is the life-bar sheet and its copy is made.
    /// A texture pack's copy of the sheet (`packs`) is used for the parts
    /// not redrawn. `crisp`: its digits and words redrawn too; `pictures`:
    /// its small pictures and the coin (`Settings::item_art`); `set`: the
    /// button icons to show (`None`: the game's own).
    pub fn hires(&mut self, t: &Texture, packs: Option<&mut Box<dyn TextureReplacer>>, crisp: bool, pictures: bool, set: Option<&PromptSet>) -> Option<Arc<HiRes>> {
        if t.width != sor_hudart::SHEET || t.height != sor_hudart::SHEET {
            return None;
        }
        let known = self.cache.get(&t.id);
        if matches!(known, Some(None)) {
            return None;
        }
        let shows = (crisp, pictures, set.map(PromptSet::id));
        if known.and_then(Option::as_ref).is_none_or(|s| s.shows != shows) {
            if known.is_none() && !sor_hudart::is_life_sheet(t.width, t.height, &t.texels) {
                if self.cache.len() > 32 {
                    self.cache.retain(|_, s| s.is_some());
                }
                self.cache.insert(t.id, None);
                return None;
            }
            let (pack, pending) = match packs {
                Some(p) => {
                    let r = p.replace_ui(t);
                    let pending = r.is_none() && p.pending(t.id);
                    (r, pending)
                }
                None => (None, false),
            };
            let last = self.cache.get(&t.id).and_then(Option::as_ref).and_then(|s| s.last.clone());
            if pending {
                // The pack's sheet is still being read: ask again next frame.
                return last;
            }
            let (sheet, set) = (t.clone(), set.cloned());
            let id = t.id ^ 0x6875_6461_7274_2131 ^ u64::from(crisp) ^ u64::from(pictures) << 1 ^ shows.2.unwrap_or(0).rotate_left(23);
            let made = Made::start(move || {
                let base = pack.as_ref().map(|p| (p.width, p.height, p.texels.as_slice()));
                let n = sor_hudart::SHEET * SCALE;
                let mut texels = sor_hudart::hires_sheet(&sheet.texels, base, pictures);
                if crisp {
                    HudSwap::paint_over(&sheet, &mut texels);
                }
                if let Some(set) = &set {
                    PromptSwap::paint_over(&sheet, &mut texels, set);
                }
                Some(HiRes { id, width: n, height: n, texels, levels: Default::default() })
            });
            self.cache.insert(t.id, Some(Sheet { shows, made, last }));
        }
        let s = self.cache.get_mut(&t.id)?.as_mut()?;
        if let Some(h) = s.made.get() {
            s.last = Some(h);
        }
        s.last.clone()
    }
}
