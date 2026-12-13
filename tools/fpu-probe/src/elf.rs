//! Writes a minimal PS2 executable: ELF32 little-endian MIPS, one PT_LOAD
//! segment, no sections. PCSX2's loader and the BIOS's EELOAD both only need
//! the program header.

/// Build an ELF image. `image` is loaded at `vaddr`; `mem_size` (>= image
/// length) includes the zero-filled area after it.
pub fn write(vaddr: u32, entry: u32, image: &[u8], mem_size: u32) -> Vec<u8> {
    const OFF: u32 = 0x80;
    assert!(mem_size as usize >= image.len());
    let mut f = Vec::with_capacity(OFF as usize + image.len());
    // e_ident
    f.extend_from_slice(&[0x7f, b'E', b'L', b'F', 1, 1, 1, 0]);
    f.extend_from_slice(&[0; 8]);
    let h16 = |f: &mut Vec<u8>, v: u16| f.extend_from_slice(&v.to_le_bytes());
    let h32 = |f: &mut Vec<u8>, v: u32| f.extend_from_slice(&v.to_le_bytes());
    h16(&mut f, 2); // ET_EXEC
    h16(&mut f, 8); // EM_MIPS
    h32(&mut f, 1); // EV_CURRENT
    h32(&mut f, entry);
    h32(&mut f, 52); // e_phoff
    h32(&mut f, 0); // e_shoff
    h32(&mut f, 0x2092_4001); // e_flags as ps2sdk's R5900 toolchain sets them
    h16(&mut f, 52); // e_ehsize
    h16(&mut f, 32); // e_phentsize
    h16(&mut f, 1); // e_phnum
    h16(&mut f, 40); // e_shentsize
    h16(&mut f, 0); // e_shnum
    h16(&mut f, 0); // e_shstrndx
                    // Program header.
    h32(&mut f, 1); // PT_LOAD
    h32(&mut f, OFF);
    h32(&mut f, vaddr);
    h32(&mut f, vaddr);
    h32(&mut f, image.len() as u32);
    h32(&mut f, mem_size);
    h32(&mut f, 7); // RWX
    h32(&mut f, 0x80);
    f.resize(OFF as usize, 0);
    f.extend_from_slice(image);
    f
}
