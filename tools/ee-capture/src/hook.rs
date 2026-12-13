//! Entry hooks that pause the game at a function and save its registers.
//!
//! The capture writes a small amount of MIPS machine code into the
//! running game's RAM over PINE. It is generated here as instruction
//! words (this is test tooling: nothing here is part of the shipped
//! engine, and no assembly source exists). It lives in a *cave*: the code
//! of a function the game runs only at boot (`classSYSTEM::init` by
//! default), so overwriting it changes nothing while the game runs.
//!
//! Cave layout:
//!
//! ```text
//! +0x000  mailbox: STATE, SEQ, HOOK (ra of the hit), COUNT, GPR[32] x 16, FPR[32] x 4
//! +0x300  the shared save routine S
//! ...     one 7-word trampoline per hooked site
//! ```
//!
//! A hooked site's first two instructions become `j T; nop`. The
//! trampoline `T` saves `$ra` and calls `S`, then runs the two original
//! instructions and jumps back to `site + 8`:
//!
//! ```text
//! T+0   sq    ra, -32(sp)
//! T+4   jal   S
//! T+8   addiu sp, sp, -48       (delay slot)
//! T+12  <original instruction 0>
//! T+16  <original instruction 1>
//! T+20  j     site + 8
//! T+24  nop
//! ```
//!
//! `S` saves `$at` and `$v0` to the 48-byte frame, then, if the mailbox is
//! free (`STATE == 0`), claims it, stores every GPR and FPR as they were at
//! the site, sets `COUNT` to the plan's spin limit and `STATE = 1`, and
//! spins until the host writes `STATE = 0` (taken: the host has saved a
//! state) or anything else (`3`: hooks disabled). Every turn of the spin
//! counts `COUNT` down; at zero `S` sets `STATE = 3` and lets the game go
//! on, so a hook that fires with nobody listening (the capture tool closed,
//! or a save state with hooks in it loaded later) costs one short pause and
//! then disables every hook. The host answers a hit by writing a long
//! `COUNT` (it holds the game while it saves). A hit while the mailbox is
//! busy (another thread is paused, or hooks are disabled) passes straight
//! through. `S` restores
//! `$at`, `$v0`, `$ra` and `$sp` and returns to `T+12`. No other register
//! is changed, and `S` touches memory only in its own 48-byte frame and in
//! the mailbox.

use ee_oracle::Memory;

pub const MB_STATE: u32 = 0x000;
pub const MB_SEQ: u32 = 0x004;
pub const MB_HOOK: u32 = 0x008;
/// Spin turns left before a paused hook gives up and disables hooks.
pub const MB_COUNT: u32 = 0x00C;
pub const MB_GPR: u32 = 0x010;
pub const MB_FPR: u32 = 0x210;
pub const MB_SIZE: u32 = 0x300;
/// Mailbox states.
pub const STATE_IDLE: u32 = 0;
pub const STATE_HIT: u32 = 1;
pub const STATE_SAVING: u32 = 2;
pub const STATE_DISABLED: u32 = 3;
/// Trampoline size in bytes, and where `S` returns to in it.
pub const TRAMP_SIZE: u32 = 28;
pub const TRAMP_RET: u32 = 12;
/// Bytes `S` moves `$sp` down by (the saved `$sp` is this much lower).
pub const FRAME: u32 = 48;

/// Spin turns a hit waits for the host (11 instructions a turn: about a
/// second of game time at full speed, a few seconds in the interpreter).
pub const DEFAULT_SPIN_LIMIT: u32 = 0x0200_0000;
/// What the host writes to `COUNT` while it holds a hit to save a state.
pub const HOLD_COUNT: u32 = 0x1000_0000;

/// Default cave: `classSYSTEM::init`, 2,680 bytes, run once at boot.
pub const DEFAULT_CAVE: (u32, u32) = (0x1e9430, 2680);

const AT: u32 = 1;
const V0: u32 = 2;
const SP: u32 = 29;
const RA: u32 = 31;

fn itype(op: u32, rs: u32, rt: u32, imm: i32) -> u32 {
    (op << 26) | (rs << 21) | (rt << 16) | (imm as u32 & 0xFFFF)
}
pub fn addiu(rt: u32, rs: u32, imm: i32) -> u32 {
    itype(0x09, rs, rt, imm)
}
pub fn lui(rt: u32, imm: u32) -> u32 {
    itype(0x0F, 0, rt, imm as i32)
}
pub fn ori(rt: u32, rs: u32, imm: u32) -> u32 {
    itype(0x0D, rs, rt, imm as i32)
}
pub fn lw(rt: u32, off: i32, base: u32) -> u32 {
    itype(0x23, base, rt, off)
}
pub fn sw(rt: u32, off: i32, base: u32) -> u32 {
    itype(0x2B, base, rt, off)
}
pub fn lq(rt: u32, off: i32, base: u32) -> u32 {
    itype(0x1E, base, rt, off)
}
pub fn sq(rt: u32, off: i32, base: u32) -> u32 {
    itype(0x1F, base, rt, off)
}
pub fn swc1(ft: u32, off: i32, base: u32) -> u32 {
    itype(0x39, base, ft, off)
}
pub fn daddu(rd: u32, rs: u32, rt: u32) -> u32 {
    (rs << 21) | (rt << 16) | (rd << 11) | 0x2D
}
pub fn jr(rs: u32) -> u32 {
    (rs << 21) | 0x08
}
pub fn j(target: u32) -> u32 {
    (0x02 << 26) | ((target >> 2) & 0x03FF_FFFF)
}
pub fn jal(target: u32) -> u32 {
    (0x03 << 26) | ((target >> 2) & 0x03FF_FFFF)
}
fn branch(op: u32, rs: u32, rt: u32, pc: u32, target: u32) -> u32 {
    let off = (target.wrapping_sub(pc + 4) as i32) >> 2;
    itype(op, rs, rt, off)
}
pub const NOP: u32 = 0;

/// True for any instruction that transfers control or traps: branches,
/// jumps, `syscall`, `break`, `eret`. Such instructions cannot be moved
/// into a trampoline (relative targets, delay slots).
pub fn is_control(w: u32) -> bool {
    let op = w >> 26;
    let rs = (w >> 21) & 31;
    match op {
        0x00 => matches!(w & 0x3F, 0x08 | 0x09 | 0x0C | 0x0D),
        0x01..=0x07 | 0x14..=0x17 => true,
        0x10..=0x12 => rs == 0x08 || (op == 0x10 && w & 0x3F == 0x18),
        _ => false,
    }
}

/// Target of a branch or `j`/`jal` at `pc`, if it has a fixed one.
pub fn branch_target(pc: u32, w: u32) -> Option<u32> {
    let op = w >> 26;
    let rs = (w >> 21) & 31;
    let rel = || {
        Some(
            pc.wrapping_add(4)
                .wrapping_add(((w as u16 as i16 as i32) << 2) as u32),
        )
    };
    match op {
        0x01 | 0x04..=0x07 | 0x14..=0x17 => rel(),
        0x10..=0x12 if rs == 0x08 => rel(),
        0x02 | 0x03 => Some((pc.wrapping_add(4) & 0xF000_0000) | ((w & 0x03FF_FFFF) << 2)),
        _ => None,
    }
}

/// Check that `site` inside the function `[start, start + size)` can be
/// hooked, and return its two original instructions.
pub fn check_site(mem: &Memory, start: u32, size: u32, site: u32) -> Result<[u32; 2], String> {
    let end = start + size;
    if site % 4 != 0 || site < start || site + 8 > end {
        return Err(format!(
            "{site:#x} is not 8 bytes inside {start:#x}..{end:#x}"
        ));
    }
    let rd = |a: u32| {
        mem.read_u32(a)
            .map_err(|f| format!("cannot read {:#x}: {f:?}", f.addr))
    };
    let w = [rd(site)?, rd(site + 4)?];
    if let Some(i) = w.iter().position(|&x| is_control(x)) {
        return Err(format!(
            "instruction {} at {:#x} ({:08x}) is a branch, jump or trap",
            i,
            site + 4 * i as u32,
            w[i]
        ));
    }
    if site > start && is_control(rd(site - 4)?) {
        return Err(format!("{site:#x} is a delay slot"));
    }
    let mut pc = start;
    while pc < end {
        let x = rd(pc)?;
        if branch_target(pc, x) == Some(site + 4) {
            return Err(format!(
                "{pc:#x} branches to {:#x}, inside the patch",
                site + 4
            ));
        }
        pc += 4;
    }
    Ok(w)
}

/// One hooked site.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hook {
    /// Function the site belongs to.
    pub func: u32,
    pub site: u32,
    pub orig: [u32; 2],
    pub tramp: u32,
}

impl Hook {
    pub fn patch(&self) -> [u32; 2] {
        [j(self.tramp), NOP]
    }

    pub fn tramp_code(&self, s: u32) -> [u32; 7] {
        [
            sq(RA, -32, SP),
            jal(s),
            addiu(SP, SP, -(FRAME as i32)),
            self.orig[0],
            self.orig[1],
            j(self.site + 8),
            NOP,
        ]
    }
}

/// Where the hook code goes.
#[derive(Debug, Clone)]
pub struct Plan {
    pub mailbox: u32,
    pub s_addr: u32,
    pub s_code: Vec<u32>,
    pub spin_limit: u32,
    pub caves: Vec<(u32, u32)>,
    /// Trampoline addresses, in allocation order.
    pub slots: Vec<u32>,
}

/// The shared save routine for a mailbox at `mb`, at address `s`.
pub fn save_routine(mb: u32, s: u32, spin_limit: u32) -> Vec<u32> {
    let spin_limit = spin_limit.max(1);
    let mut c = vec![
        sq(AT, 0, SP),
        sq(V0, 32, SP),
        lui(AT, mb >> 16),
        ori(AT, AT, mb & 0xFFFF),
        lw(V0, MB_STATE as i32, AT),
        0, // bne v0, zero, out   (patched below)
        NOP,
        addiu(V0, 0, STATE_SAVING as i32),
        sw(V0, MB_STATE as i32, AT),
    ];
    let bne_at = 5;
    for r in 3..=30 {
        c.push(sq(r, (MB_GPR + 16 * r) as i32, AT));
    }
    for (slot, reg) in [(0, AT), (32, V0), (16, RA)] {
        c.push(lq(V0, slot, SP));
        c.push(sq(V0, (MB_GPR + 16 * reg) as i32, AT));
    }
    c.push(sw(RA, MB_HOOK as i32, AT));
    for f in 0..32 {
        c.push(swc1(f, (MB_FPR + 4 * f) as i32, AT));
    }
    c.extend([
        lw(V0, MB_SEQ as i32, AT),
        addiu(V0, V0, 1),
        sw(V0, MB_SEQ as i32, AT),
        lui(V0, spin_limit >> 16),
        ori(V0, V0, spin_limit & 0xFFFF),
        sw(V0, MB_COUNT as i32, AT),
        addiu(V0, 0, STATE_HIT as i32),
        sw(V0, MB_STATE as i32, AT),
    ]);
    // spin: while STATE == HIT and --COUNT != 0 keep waiting; when COUNT
    // runs out, STATE = DISABLED and go on.
    let spin = c.len() as u32;
    c.extend([
        lw(V0, MB_STATE as i32, AT),
        addiu(V0, V0, -(STATE_HIT as i32)),
    ]);
    let bne_released = c.len();
    c.extend([
        0, // bne v0, zero, out   (patched below)
        NOP,
        lw(V0, MB_COUNT as i32, AT),
        addiu(V0, V0, -1),
        sw(V0, MB_COUNT as i32, AT),
    ]);
    let bne_more = c.len() as u32;
    c.push(branch(0x05, V0, 0, s + 4 * bne_more, s + 4 * spin));
    c.push(NOP);
    c.extend([
        addiu(V0, 0, STATE_DISABLED as i32),
        sw(V0, MB_STATE as i32, AT),
    ]);
    let out = c.len() as u32;
    c.extend([
        lq(V0, 32, SP),
        daddu(AT, RA, 0),
        lq(RA, 16, SP),
        addiu(SP, SP, FRAME as i32),
        jr(AT),
        lq(AT, -(FRAME as i32), SP),
    ]);
    c[bne_at] = branch(0x05, V0, 0, s + 4 * bne_at as u32, s + 4 * out);
    c[bne_released] = branch(0x05, V0, 0, s + 4 * bne_released as u32, s + 4 * out);
    c
}

impl Plan {
    /// Lay out the mailbox and `S` at the start of the first cave and
    /// trampoline slots in what remains of every cave.
    pub fn new(caves: &[(u32, u32)]) -> Result<Plan, String> {
        Plan::with_spin_limit(caves, DEFAULT_SPIN_LIMIT)
    }

    /// [`Plan::new`] with a given spin limit (tests use a short one).
    pub fn with_spin_limit(caves: &[(u32, u32)], spin_limit: u32) -> Result<Plan, String> {
        let &(base, size) = caves.first().ok_or("no cave")?;
        let mailbox = (base + 15) & !15;
        let s_addr = mailbox + MB_SIZE;
        let s_code = save_routine(mailbox, s_addr, spin_limit);
        let first_free = s_addr + 4 * s_code.len() as u32;
        if first_free > base + size {
            return Err(format!(
                "cave {base:#x}+{size:#x} is too small for the mailbox"
            ));
        }
        let mut slots = Vec::new();
        for (i, &(b, n)) in caves.iter().enumerate() {
            let mut a = if i == 0 { first_free } else { b };
            while a + TRAMP_SIZE <= b + n {
                slots.push(a);
                a += TRAMP_SIZE;
            }
        }
        Ok(Plan {
            mailbox,
            s_addr,
            s_code,
            spin_limit,
            caves: caves.to_vec(),
            slots,
        })
    }

    /// The hook a hit came from, by the `$ra` it saved in the mailbox.
    pub fn slot_of(&self, hook_ra: u32) -> Option<usize> {
        let t = hook_ra.checked_sub(TRAMP_RET)?;
        self.slots.iter().position(|&s| s == t)
    }

    /// True if `addr` lies inside a cave.
    pub fn in_cave(&self, addr: u32) -> bool {
        self.caves.iter().any(|&(b, n)| (b..b + n).contains(&addr))
    }
}

/// Registers saved by a hit, as the site saw them.
#[derive(Debug, Clone)]
pub struct Hit {
    pub seq: u32,
    pub hook_ra: u32,
    pub gpr: [u128; 32],
    pub fpr: [u32; 32],
}

impl Hit {
    /// Decode a mailbox image (`MB_SIZE` bytes). `$sp` is corrected for
    /// the frame `S` made.
    pub fn from_mailbox(b: &[u8]) -> Hit {
        let u32_at =
            |a: u32| u32::from_le_bytes(b[a as usize..a as usize + 4].try_into().expect("4"));
        let mut gpr = [0u128; 32];
        for (r, g) in gpr.iter_mut().enumerate().skip(1) {
            let a = (MB_GPR + 16 * r as u32) as usize;
            *g = u128::from_le_bytes(b[a..a + 16].try_into().expect("16"));
        }
        let sp = (gpr[29] as u64).wrapping_add(u64::from(FRAME));
        gpr[29] = (gpr[29] & !u128::from(u64::MAX)) | u128::from(sp);
        let mut fpr = [0u32; 32];
        for (f, v) in fpr.iter_mut().enumerate() {
            *v = u32_at(MB_FPR + 4 * f as u32);
        }
        Hit {
            seq: u32_at(MB_SEQ),
            hook_ra: u32_at(MB_HOOK),
            gpr,
            fpr,
        }
    }
}

/// Put back the original bytes of every patched place (sites and caves)
/// into a RAM image taken while hooks were installed.
pub fn unpatch(ram: &mut [u8], pristine: &Memory, plan: &Plan, sites: &[u32]) {
    let mut restore = |addr: u32, len: u32| {
        if let Ok(b) = pristine.read_bytes(addr, len) {
            let a = (addr & 0x01FF_FFFF) as usize;
            ram[a..a + len as usize].copy_from_slice(&b);
        }
    };
    for &(b, n) in &plan.caves {
        restore(b, n);
    }
    for &s in sites {
        restore(s, 8);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodings() {
        assert_eq!(addiu(SP, SP, -80), 0x27bd_ffb0);
        assert_eq!(lui(4, 0x57), 0x3c04_0057);
        assert_eq!(jal(0x3e55b0), 0x0c0f_956c);
        assert_eq!(sq(18, 32, SP), 0x7fb2_0020);
        assert!(is_control(jal(0x100000)));
        assert!(is_control(jr(31)));
        assert!(!is_control(addiu(4, 4, 1)));
        assert_eq!(branch_target(0x1e9ef8, 0x1040_000b), Some(0x1e9f28));
    }

    #[test]
    fn plan_capacity_and_lookup() {
        let p = Plan::new(&[DEFAULT_CAVE]).unwrap();
        assert_eq!(p.mailbox % 16, 0);
        assert!(p.slots.len() >= 50, "{} slots", p.slots.len());
        let last = *p.slots.last().unwrap();
        assert!(last + TRAMP_SIZE <= DEFAULT_CAVE.0 + DEFAULT_CAVE.1);
        assert_eq!(p.slot_of(p.slots[3] + TRAMP_RET), Some(3));
        assert_eq!(p.slot_of(p.slots[3]), None);
    }
}
