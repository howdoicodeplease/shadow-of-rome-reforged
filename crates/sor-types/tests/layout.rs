//! Spot checks of the generated types against layouts known from the PS2
//! hardware and the original headers. The exhaustive size and offset
//! checks are the compile-time assertions inside the crate; these tests
//! cover what those cannot: values, bitfield accessors and alignment.

use core::mem::{align_of, size_of};
use sor_ps2::Ps2F32;
use sor_types::*;

#[test]
fn pointers_are_four_byte_guest_addresses() {
    let queue = QUEUE {
        addr: 0x0010_0000,
        prev: 0,
        next: 0x0056_a900,
    };
    assert_eq!(size_of::<QUEUE>(), 12);
    assert_eq!(size_of_val(&queue.next), 4);
}

#[test]
fn ee_wide_types_keep_their_size_and_alignment() {
    assert_eq!(size_of::<QWORD>(), 16);
    assert_eq!(align_of::<QWORD>(), 16);
    assert_eq!(size_of::<DWORD>(), 8);
    // `long` is 64 bits on the EE: a DMA tag is one 64-bit word.
    assert_eq!(size_of::<DMA_TAG>(), 8);
}

#[test]
fn gs_display_register_bitfields_match_the_hardware_layout() {
    // DISPLAY1: DX 0..=11, DY 12..=22, MAGH 23..=26, MAGV 27..=28 in the
    // low word; DW 0..=11, DH 12..=22 in the high word.
    let mut display = tGS_DISPLAY1 {
        bits_0x0: 0,
        bits_0x4: 0,
    };
    display.set_DX(636);
    display.set_DY(50);
    display.set_MAGH(3);
    display.set_MAGV(1);
    display.set_DW(2559);
    display.set_DH(447);
    assert_eq!(display.bits_0x0, 636 | (50 << 12) | (3 << 23) | (1 << 27));
    assert_eq!(display.bits_0x4, 2559 | (447 << 12));
    assert_eq!(display.DX(), 636);
    assert_eq!(display.DY(), 50);
    assert_eq!(display.MAGH(), 3);
    assert_eq!(display.MAGV(), 1);
    assert_eq!(display.DW(), 2559);
    assert_eq!(display.DH(), 447);
}

#[test]
fn bitfield_setters_drop_excess_bits_and_leave_neighbours_alone() {
    let mut display = tGS_DISPLAY1 {
        bits_0x0: u32::MAX,
        bits_0x4: 0,
    };
    display.set_DY(0);
    assert_eq!(display.bits_0x0, !(0x7ff << 12));
    display.set_MAGV(0xff);
    assert_eq!(display.MAGV(), 3);
    assert_eq!(display.DX(), 0xfff);
    assert_eq!(display.DY(), 0);
}

#[test]
fn sixty_four_bit_bitfields_work() {
    let mut mode = sceGsPrmodecont { bits_0x0: 0 };
    mode.set_AC(1);
    assert_eq!(mode.bits_0x0, 1);
    mode.set_pad01(u64::MAX);
    assert_eq!(mode.bits_0x0, u64::MAX);
    assert_eq!(mode.pad01(), u64::MAX >> 1);
    assert_eq!(mode.AC(), 1);
}

#[test]
fn enums_accept_any_stored_value() {
    assert_eq!(
        SHADOW_CTRL_TYPE::SHADOW_CTRL_TYPE_PLAYER,
        SHADOW_CTRL_TYPE(0)
    );
    assert_eq!(SHADOW_CTRL_TYPE::SHADWO_CTRL_TYPE_MAX.0, -1);
    assert_eq!(size_of::<SHADOW_CTRL_TYPE>(), 4);
    assert_eq!(size_of::<WATER_TYPE>(), 1);
    let unknown = WATER_TYPE(0xee);
    assert_ne!(unknown, WATER_TYPE::WATER_TYPE_NONE);
}

#[test]
fn floats_are_ps2_floats_and_padding_is_explicit() {
    assert_eq!(size_of::<Ps2F32>(), 4);
    // CAMERA_HIT_DATA has no holes, so it can be built field by field.
    let hit = CAMERA_HIT_DATA {
        Ctrl_type: 1,
        Be_flg: 0,
        dummy8: [0; 2],
        pCtrl_data: 0,
        dummy32: [0; 2],
    };
    assert_eq!(size_of_val(&hit), 16);
    // An empty class still occupies its one byte.
    let cdvd = classCDVD { _pad0: [0] };
    assert_eq!(size_of_val(&cdvd), 1);
}

#[test]
fn base_classes_are_embedded_first() {
    assert_eq!(core::mem::offset_of!(LIGHT_POINT, base), 0);
    assert_eq!(
        core::mem::offset_of!(LIGHT_POINT, falloff),
        size_of::<LIGHT_HDR>()
    );
    assert_eq!(size_of::<classACTOR>(), 1888);
}

#[test]
fn overlapping_members_are_read_and_written_safely() {
    // A DMA tag word: QWC 0..=15, ID in byte 3, ADR in the high word.
    let mut tag = DMA_TAG::zeroed();
    tag.set_I64(0x0012_3450_3000_0008);
    let fields = tag.s0();
    assert_eq!(fields.QWC, 8);
    assert_eq!(fields.MARK, 0);
    assert_eq!(fields.ID, 0x30);
    assert_eq!(fields.ADR, 0x0012_3450);
    assert_eq!(tag.I32(), [0x3000_0008, 0x0012_3450]);

    let mut fields = tag.s0();
    fields.ID = 0x70;
    tag.set_s0(fields);
    assert_eq!(tag.I64(), 0x0012_3450_7000_0008);
    assert_eq!(tag.raw, [0x08, 0, 0, 0x70, 0x50, 0x34, 0x12, 0]);
}

#[test]
fn quadword_views_share_little_endian_bytes() {
    let mut q = QWORD::zeroed();
    q.set_I32([1, 2, 3, 0x8000_0000]);
    assert_eq!(q.I64(), [0x0000_0002_0000_0001, 0x8000_0000_0000_0003]);
    assert_eq!(
        q.I128(),
        (0x8000_0000_0000_0003u128 << 64) | 0x0000_0002_0000_0001
    );
    assert_eq!(q.I8()[4], 2);
    assert_eq!(align_of::<QWORD>(), 16);
}

#[test]
fn overlapping_members_inside_a_struct_keep_their_offsets() {
    let one = Ps2F32::ONE;
    let mut work = ADJ_OBJ_WORK::zeroed();
    work.u_0x10
        .set_size([Ps2F32::ZERO, one, Ps2F32::ZERO, Ps2F32::ZERO]);
    assert_eq!(work.u_0x10.s1().size_y, one);
    assert_eq!(work.u_0x10.s1().size_x, Ps2F32::ZERO);

    // The guest image puts `size_y` at +0x14.
    let mut image = vec![0u8; ADJ_OBJ_WORK::SIZE];
    work.write_to(&mut image);
    assert_eq!(image[0x14..0x18], one.to_bits().to_le_bytes());
    assert_eq!(ADJ_OBJ_WORK::SIZE, 160);
}

#[test]
fn guest_images_round_trip() {
    // Every byte pattern that is not a denormal float survives a read and
    // a write unchanged, including padding and overlapping members.
    let image: Vec<u8> = (0..DMA_TAG::SIZE as u8)
        .map(|i| i.wrapping_mul(37))
        .collect();
    let tag = DMA_TAG::read_from(&image);
    let mut back = vec![0u8; DMA_TAG::SIZE];
    tag.write_to(&mut back);
    assert_eq!(back, image);

    let image: Vec<u8> = (0..classACTOR::SIZE)
        .map(|i| if i % 4 == 3 { 0x3f } else { (i * 7) as u8 })
        .collect();
    let actor = classACTOR::read_from(&image);
    let mut back = vec![0u8; classACTOR::SIZE];
    actor.write_to(&mut back);
    assert_eq!(back, image);
}

#[test]
fn denormal_floats_read_as_signed_zero() {
    // An EE load keeps a denormal pattern (a store writes it back
    // unchanged); arithmetic reads it as signed zero (ADR 0003).
    let mut work = ADJ_OBJ_WORK::zeroed();
    work.u_0x10.raw[0..4].copy_from_slice(&0x8000_0001u32.to_le_bytes());
    let v = work.u_0x10.size()[0];
    assert_eq!(v.to_bits(), 0x8000_0001);
    assert_eq!(v.canonical().to_bits(), 0x8000_0000);
}

#[test]
#[should_panic]
fn short_images_are_rejected() {
    let _ = DMA_TAG::read_from(&[0; 7]);
}
