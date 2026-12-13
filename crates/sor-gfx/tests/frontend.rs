use sor_gfx::{priv_reg, Frontend};
use sor_gs::draw::DrawKind;
use sor_gs::Command;
use sor_platform::hw::{Channel, DmaEnd, DmaPacket, GS_PRIV_BASE};
use sor_vu1::ProgramTable;

fn qw(lo: u64, hi: u64) -> Vec<u8> {
    let mut v = lo.to_le_bytes().to_vec();
    v.extend_from_slice(&hi.to_le_bytes());
    v
}

/// A PACKED GIF packet drawing one sprite from (16,8) to (48,40).
fn sprite_gif() -> Vec<u8> {
    let mut pkt = Vec::new();
    let tag_lo = 1u64 | (1 << 15) | (1 << 46) | (6u64 << 47) | (3u64 << 60);
    pkt.extend(qw(tag_lo, 0x1 | (0x5 << 4) | (0x5 << 8)));
    pkt.extend(qw(0x0000_0040_0000_0080, 0x0000_0080_0000_0020));
    pkt.extend(qw((16u64 << 4) | ((8u64 << 4) << 32), 0));
    pkt.extend(qw((48u64 << 4) | ((40u64 << 4) << 32), 0));
    pkt
}

fn one_sprite(cmds: &[Command]) {
    let draws: Vec<_> = cmds
        .iter()
        .filter_map(|c| match c {
            Command::Draw(d) => Some(d),
            _ => None,
        })
        .collect();
    assert_eq!(draws.len(), 1);
    assert_eq!(draws[0].kind, DrawKind::Sprites);
    assert_eq!(draws[0].vertices[0].x, 16.0);
    assert_eq!(draws[0].vertices[4].y, 40.0);
}

#[test]
fn gif_channel_is_path3() {
    let mut f = Frontend::new(ProgramTable::new());
    f.submit(&[DmaPacket {
        channel: Channel::Gif,
        data: sprite_gif(),
        end: DmaEnd::Done,
        chunks: Vec::new(),
    }]);
    one_sprite(&f.take_commands());
    assert_eq!(f.stats.gif_packets, 1);
}

#[test]
fn vif1_direct_reaches_the_gs() {
    let gif = sprite_gif();
    let mut data = Vec::new();
    // NOP x3, then DIRECT with the qword count, so the GIF data is aligned.
    for _ in 0..3 {
        data.extend_from_slice(&0u32.to_le_bytes());
    }
    let direct = (0x50u32 << 24) | (gif.len() as u32 / 16);
    data.extend_from_slice(&direct.to_le_bytes());
    data.extend_from_slice(&gif);
    let mut f = Frontend::new(ProgramTable::new());
    f.submit_one(Channel::Vif1, &data);
    one_sprite(&f.take_commands());
    assert!(f.stats.unsupported_vu1.is_empty());
}

#[test]
fn display_registers_follow_the_log() {
    let mut f = Frontend::new(ProgramTable::new());
    let dispfb = 56 | (8 << 9);
    f.apply_writes(&[
        (GS_PRIV_BASE + priv_reg::PMODE, 0x66),
        (GS_PRIV_BASE + priv_reg::DISPFB1, dispfb),
        (0x1000_8000, 1), // a DMA register: not ours
    ]);
    assert_eq!(f.gs.priv_regs.pmode, 0x66);
    let c = f.gs.priv_regs.circuit(0);
    assert_eq!((c.fbp, c.fbw), (56, 8));
}

#[test]
fn vsync_ends_a_frame_and_other_channels_are_counted() {
    let mut f = Frontend::new(ProgramTable::new());
    f.submit_one(Channel::Sif0, &[0; 16]);
    f.vsync(0);
    assert!(matches!(
        f.take_commands().last(),
        Some(Command::VSync { .. })
    ));
    assert_eq!(f.stats.ignored.get("sif0"), Some(&1));
}
