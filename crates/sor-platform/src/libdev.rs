//! `libdev` reset of VIF0 / VU0, ported from the retail ELF (0x103ce8).

use crate::hw::Hardware;
use crate::libgraph::push_fifo;
use crate::mem::GuestMem;

/// `VIF0_FBRST`, `VIF0_ERR`, `VIF0_MARK`, the VIF0 FIFO.
pub const VIF0_FBRST: u32 = 0x1000_3810;
pub const VIF0_ERR: u32 = 0x1000_3820;
pub const VIF0_MARK: u32 = 0x1000_3830;
pub const VIF0_FIFO: u32 = 0x1000_4000;
/// Two quadwords of initial VIF codes pushed into the VIF0 FIFO (retail
/// `.data`).
pub const VIF0_INIT: u32 = 0x0041_f620;

/// 0x103ce8 (`sceDevVif0Reset` + `sceDevVu0Reset` inlined): clears
/// `VIF0_MARK` and `VIF0_ERR`, resets VIF0 (`FBRST = 1`) and VU0, and
/// pushes the two quadwords at [`VIF0_INIT`] into the VIF0 FIFO.
///
/// As in `sceGsResetPath`, a 128-bit FIFO store becomes two 64-bit
/// hardware writes (low half first, high half at +8), and the VU0 reset
/// (`ctc2` to the VU `FBRST` control register, bit 1) is dropped: it has
/// no register address and the port's VU0 keeps no state to reset.
pub fn sce_dev_vif0_reset(mem: &mut dyn GuestMem, hw: &mut Hardware) {
    hw.write(mem, VIF0_MARK, 0);
    hw.write(mem, VIF0_ERR, 0);
    hw.write(mem, VIF0_FBRST, 1);
    push_fifo(mem, hw, VIF0_FIFO, VIF0_INIT);
    push_fifo(mem, hw, VIF0_FIFO, VIF0_INIT + 16);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mem::PagedMem;

    #[test]
    fn reset_sequence() {
        let mut m = PagedMem::new();
        let mut hw = Hardware::new();
        m.write_u64(VIF0_INIT, 0xaa);
        m.write_u64(VIF0_INIT + 24, 0xbb);
        sce_dev_vif0_reset(&mut m, &mut hw);
        assert_eq!(
            hw.take_log(),
            vec![
                (VIF0_MARK, 0),
                (VIF0_ERR, 0),
                (VIF0_FBRST, 1),
                (VIF0_FIFO, 0xaa),
                (VIF0_FIFO + 8, 0),
                (VIF0_FIFO, 0),
                (VIF0_FIFO + 8, 0xbb),
            ]
        );
    }
}
