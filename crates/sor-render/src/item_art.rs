//! The item pictures (weapons, shields, food, vases, about 30 texels each)
//! sharp at high resolutions: the sheets the item box and the pick-up
//! names draw them from are swapped for 8x copies with clean outlines
//! ([`sor_hudart::sharpen`]). Nothing is drawn anew, so every picture stays
//! the game's (or a texture pack's). The game still places them. PC option
//! (`Settings::item_art`); the HUD sheet's own small pictures and its coin
//! go with it (see `hud_art`).

use sor_fast::HashMap;
use std::sync::Arc;

use sor_gs::tex::{Texture, TextureReplacer};

use crate::font::{HiRes, Made};
use crate::font::textpic;

/// Pixels of the copy per sheet texel.
pub const SCALE: u32 = sor_hudart::SCALE;

/// The sheets: size, runtime texture id, and the pattern that finds them
/// whatever their palette (`textpic::pattern`).
const SHEETS: &[((u32, u32), u64, u64)] = &[
    // Agrippa's weapons, shields and food.
    ((256, 256), 0x056d_77db_46d1_51e5, 0xb5b6_84b0_78d7_39a3),
    // Octavianus's items under "You Failed!": English, German, French,
    // Spanish, Italian.
    ((256, 128), 0xddbb_393f_080b_e43a, 0x8e1f_ff33_d888_6719),
    ((256, 128), 0x46d3_4513_03b3_0ef7, 0xe24f_9235_a3cc_b74b),
    ((256, 128), 0x93e7_b838_7d88_2795, 0x8339_a770_b8ac_4362),
    ((256, 128), 0x2c24_cb3d_67b6_ba0a, 0xcdde_9454_d7b3_cada),
    ((256, 128), 0xa92b_385a_ac99_ba1a, 0x4a17_2c55_42fb_5ce8),
    // The weapon kinds, upright and leaning.
    ((256, 256), 0x27b1_d34d_c75b_76f5, 0xbdff_65e6_2408_32e1),
    ((256, 256), 0x671b_c0df_7ac4_64ce, 0xb616_02bb_7ab4_c92b),
];

/// Whether `t` is one of the sheets.
fn known(t: &Texture) -> bool {
    let mut sized = SHEETS.iter().filter(|s| s.0 == (t.width, t.height)).peekable();
    if sized.peek().is_none() {
        return false;
    }
    if SHEETS.iter().any(|s| s.1 == t.id) {
        return true;
    }
    textpic::pattern(&t.texels).is_some_and(|k| k != 0 && sized.any(|s| s.2 == k))
}

#[derive(Default)]
pub struct ItemArt {
    /// Texture id, with crisp text or not -> its copy (`None`: not one of
    /// the sheets).
    cache: HashMap<(u64, bool), Option<Made<HiRes>>>,
}

impl ItemArt {
    /// The copy for `t` if it is one of the sheets and its copy is made
    /// (on a worker thread, a second or two; the game's own is drawn
    /// meanwhile). A texture pack's copy (`packs`) is the one sharpened.
    /// `crisp`: the words on the sheet redrawn too.
    pub fn hires(&mut self, t: &Texture, packs: Option<&mut Box<dyn TextureReplacer>>, crisp: bool) -> Option<Arc<HiRes>> {
        if t.width != 256 {
            return None;
        }
        let key = (t.id, crisp);
        if let Some(m) = self.cache.get_mut(&key) {
            return m.as_mut()?.get();
        }
        if self.cache.len() > 1024 {
            self.cache.retain(|_, m| m.is_some());
        }
        if !known(t) {
            self.cache.insert(key, None);
            return None;
        }
        let pack = match packs {
            Some(p) => {
                let r = p.replace_ui(t);
                if r.is_none() && p.pending(t.id) {
                    // Still being read: ask again next picture.
                    return None;
                }
                r
            }
            None => None,
        };
        // One copy of a sheet is kept, not one of each setting.
        self.cache.remove(&(t.id, !crisp));
        let sheet = t.clone();
        let mut made = Made::start(move || {
            let base = pack.as_ref().map(|p| (p.width, p.height, p.texels.as_slice()));
            let (width, height) = (sheet.width * SCALE, sheet.height * SCALE);
            let texels = sor_hudart::sharpen(&sheet.texels, sheet.width, sheet.height, base, SCALE);
            if let Some(pic) = textpic::find(sheet.id, sheet.width, sheet.height, &sheet.texels).filter(|_| crisp) {
                let base = textpic::Base { width, height, texels: &texels, wide: false };
                let words = textpic::build(pic, sheet.id, &sheet.texels, Some(base), None);
                return Some(HiRes { id: words.id ^ 0x6974_656d_6172_7421, ..words });
            }
            Some(HiRes { id: sheet.id ^ 0x6974_656d_6172_7421, width, height, texels, levels: Default::default() })
        });
        let r = made.get();
        self.cache.insert(key, Some(made));
        r
    }
}
