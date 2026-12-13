//! `c_shop`: shop screen (`classSHOP`).

use sor_ps2::Ps2F32;

use crate::guest::Guest;

/// `classSHOP::data_init()` at 0x30b970.
///
/// Forgets the loaded shop data: animated sprite (+0x44), texture handle
/// (+0x48) and shop data (+0x0) pointers to 0.
pub fn shop_data_init(g: &mut dyn Guest, shop: u32) {
    g.write_u32(shop.wrapping_add(68), 0);
    g.write_u32(shop.wrapping_add(72), 0);
    g.write_u32(shop, 0);
}

pub fn shop_data_init_run(g: &mut dyn Guest, i: &[u64], _: &[Ps2F32]) -> (u64, Ps2F32) {
    shop_data_init(g, i[0] as u32);
    (0, Ps2F32::ZERO)
}
