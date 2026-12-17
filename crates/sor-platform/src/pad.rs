//! Controllers: `libpad` (`scePad*`).
//!
//! The host's input for the current tick ([`PadInput`]) is presented as a
//! DualShock 2 that is plugged in, stable and in pressure-sensitive analog
//! mode, which is the path `classPAD::pad_read` (0x12d7e0) walks to its
//! fully-featured state: `GetState` 6, `InfoMode` id 7, `GetReqState` 0,
//! `InfoPressMode` 1, then `scePadRead` frames. Actuator output (rumble)
//! becomes data for the host.

use crate::mem::GuestMem;
use crate::snapshot::{Reader, SnapError, Snapshot, Writer};

/// `scePadGetState`: stable, ready for commands.
pub const STATE_STABLE: i32 = 6;
pub const STATE_DISCONN: i32 = 0;
/// `scePadGetReqState`: last request complete.
pub const REQ_COMPLETE: i32 = 0;
/// Controller ids for `scePadInfoMode`.
pub const ID_DUALSHOCK: i32 = 7;
/// `scePadInfoMode` terms.
pub const MODE_CUR_ID: i32 = 1;
pub const MODE_CUR_EXID: i32 = 2;
pub const MODE_CUR_OFFS: i32 = 3;
pub const MODE_TABLE: i32 = 4;

/// One tick of host input for one controller.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PadInput {
    pub connected: bool,
    /// Active-high, libpad's layout (`(data[2] << 8) | data[3]`, inverted).
    pub buttons: u16,
    /// Right X, right Y, left X, left Y; 0x80 is centred.
    pub sticks: [u8; 4],
    /// Pressure for right, left, up, down, triangle, circle, cross, square,
    /// L1, R1, L2, R2; `None` derives 0xff / 0 from `buttons`.
    pub pressure: Option<[u8; 12]>,
}

impl Default for PadInput {
    fn default() -> Self {
        PadInput {
            connected: true,
            buttons: 0,
            sticks: [0x80; 4],
            pressure: None,
        }
    }
}

/// libpad button bits, in pressure-table order.
const PRESSURE_BITS: [u16; 12] = [
    0x0020, // right
    0x0080, // left
    0x0010, // up
    0x0040, // down
    0x1000, // triangle
    0x2000, // circle
    0x4000, // cross
    0x8000, // square
    0x0400, // L1
    0x0800, // R1
    0x0100, // L2
    0x0200, // R2
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Port {
    pub open: bool,
    pub dma_buf: u32,
    pub press_mode: bool,
    /// Main mode chosen with `scePadSetMainMode` (1 = analog).
    pub main_mode: i32,
    pub input: PadInputSnap,
    /// Last actuator data (small motor on/off, large motor strength).
    pub actuator: [u8; 6],
    pub actuator_changed: bool,
}

/// [`PadInput`] in a snapshot-friendly form.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PadInputSnap(pub PadInput);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pads {
    pub inited: bool,
    pub ports: [Port; 2],
    /// A multitap on port 1: its slots B, C, D (the game's sockets 1..3,
    /// which it reads for players 2..4). Nothing is plugged in there
    /// unless the host gives a slot input (co-op), so the game sees what
    /// it always saw: no multitap.
    pub tap: [Port; 3],
}

impl Port {
    /// A multitap slot with nothing plugged in.
    fn tap_default() -> Port {
        let mut p = Port::default();
        p.input.0.connected = false;
        p
    }
}

impl Default for Pads {
    fn default() -> Self {
        Pads {
            inited: false,
            ports: Default::default(),
            tap: [Port::tap_default(); 3],
        }
    }
}

impl Pads {
    pub fn new() -> Self {
        Self::default()
    }

    /// Host input for the coming tick.
    pub fn set_input(&mut self, port: usize, input: PadInput) {
        if let Some(p) = self.ports.get_mut(port) {
            p.input = PadInputSnap(input);
        }
    }

    /// Host input for player `n` (0 = port 1, 1..3 = the multitap's
    /// slots B..D on port 1, where the game looks for players 2..4).
    pub fn set_player_input(&mut self, n: usize, input: PadInput) {
        if n == 0 {
            self.set_input(0, input);
        } else if let Some(p) = self.tap.get_mut(n - 1) {
            p.input = PadInputSnap(input);
        }
    }

    /// Unplugs the multitap's controllers (back to single player).
    pub fn unplug_tap(&mut self) {
        for p in &mut self.tap {
            p.input.0.connected = false;
        }
    }

    /// Whether a controller is (or was) in a multitap slot: then
    /// snapshots carry the slots ("PAD2").
    fn tap_used(&self) -> bool {
        self.tap.iter().any(|p| {
            p.input.0.connected || p.press_mode || p.main_mode != 0 || p.actuator != [0; 6]
        })
    }

    /// The port (and slot) a socket names.
    fn socket(&self, port: i32, slot: i32) -> Option<&Port> {
        match (port, slot) {
            (_, 0) => self.ports.get(usize::try_from(port).ok()?),
            (0, 1..=3) => self.tap.get(slot as usize - 1),
            _ => None,
        }
    }

    fn socket_mut(&mut self, port: i32, slot: i32) -> Option<&mut Port> {
        match (port, slot) {
            (_, 0) => self.ports.get_mut(usize::try_from(port).ok()?),
            (0, 1..=3) => self.tap.get_mut(slot as usize - 1),
            _ => None,
        }
    }

    /// Actuator changes since the last call: (port, data).
    pub fn take_rumble(&mut self) -> Vec<(usize, [u8; 6])> {
        let mut out = Vec::new();
        for (i, p) in self.ports.iter_mut().enumerate() {
            if p.actuator_changed {
                p.actuator_changed = false;
                out.push((i, p.actuator));
            }
        }
        out
    }

    /// `scePadInit(mode)`: 1.
    pub fn init(&mut self) -> i32 {
        self.inited = true;
        1
    }

    /// `scePadPortOpen(port, slot, dma_buf)`: 1, or 0 for a bad port.
    pub fn port_open(&mut self, port: i32, slot: i32, buf: u32) -> i32 {
        match self.socket_mut(port, slot) {
            Some(p) => {
                p.open = true;
                // (Only port slots keep it: a multitap slot's is not
                // saved in single-player snapshots, and nothing reads it.)
                if slot == 0 {
                    p.dma_buf = buf;
                }
                p.press_mode = false;
                1
            }
            _ => 0,
        }
    }

    fn live(&self, port: i32, slot: i32) -> Option<&Port> {
        self.socket(port, slot)
            .filter(|p| p.open && p.input.0.connected)
    }

    /// `scePadGetState(port, slot)`.
    pub fn get_state(&self, port: i32, slot: i32) -> i32 {
        if self.live(port, slot).is_some() {
            STATE_STABLE
        } else {
            STATE_DISCONN
        }
    }

    /// `scePadGetReqState(port, slot)`.
    pub fn get_req_state(&self, _port: i32, _slot: i32) -> i32 {
        REQ_COMPLETE
    }

    /// `scePadInfoMode(port, slot, term, offs)`.
    pub fn info_mode(&self, port: i32, slot: i32, term: i32, offs: i32) -> i32 {
        if self.live(port, slot).is_none() {
            return 0;
        }
        match term {
            MODE_CUR_ID | MODE_CUR_EXID => ID_DUALSHOCK,
            MODE_CUR_OFFS => 1,
            // Mode table: digital (4) and analog (7).
            MODE_TABLE => match offs {
                -1 => 2,
                0 => 4,
                1 => ID_DUALSHOCK,
                _ => 0,
            },
            _ => 0,
        }
    }

    /// `scePadSetMainMode(port, slot, offs, lock)`: 1 when accepted.
    pub fn set_main_mode(&mut self, port: i32, slot: i32, offs: i32, _lock: i32) -> i32 {
        if self.live(port, slot).is_none() || !(0..2).contains(&offs) {
            return 0;
        }
        if let Some(p) = self.socket_mut(port, slot) {
            p.main_mode = offs;
        }
        1
    }

    /// `scePadInfoPressMode(port, slot)`: 1, pressure is supported.
    pub fn info_press_mode(&self, port: i32, slot: i32) -> i32 {
        i32::from(self.live(port, slot).is_some())
    }

    /// `scePadEnterPressMode(port, slot)`: 1.
    pub fn enter_press_mode(&mut self, port: i32, slot: i32) -> i32 {
        if self.live(port, slot).is_none() {
            return 0;
        }
        if let Some(p) = self.socket_mut(port, slot) {
            p.press_mode = true;
        }
        1
    }

    /// `scePadSetActAlign(port, slot, data)`: 1.
    pub fn set_act_align(&mut self, port: i32, slot: i32) -> i32 {
        i32::from(self.live(port, slot).is_some())
    }

    /// `scePadSetActDirect(port, slot, data)`: 1; the six actuator bytes
    /// become rumble output.
    pub fn set_act_direct(&mut self, m: &mut dyn GuestMem, port: i32, slot: i32, data: u32) -> i32 {
        if self.live(port, slot).is_none() {
            return 0;
        }
        let mut a = [0u8; 6];
        m.read_bytes(data, &mut a);
        if let Some(p) = self.socket_mut(port, slot) {
            if p.actuator != a {
                p.actuator = a;
                p.actuator_changed = true;
            }
        }
        1
    }

    /// `scePadRead(port, slot, data)`: writes the 32-byte frame and returns
    /// its length, or 0 with no controller.
    pub fn read(&mut self, m: &mut dyn GuestMem, port: i32, slot: i32, data: u32) -> i32 {
        let Some(p) = self.live(port, slot) else {
            m.write_bytes(data, &[0u8; 32]);
            return 0;
        };
        let frame = frame(p.input.0, p.press_mode);
        m.write_bytes(data, &frame);
        32
    }
}

/// The 32 bytes `scePadRead` delivers for a DualShock 2.
pub fn frame(input: PadInput, press_mode: bool) -> [u8; 32] {
    let mut f = [0u8; 32];
    // [0] status (0 = ok), [1] id << 4 | data halfwords.
    f[1] = if press_mode { 0x79 } else { 0x73 };
    let on = !input.buttons;
    f[2] = (on >> 8) as u8;
    f[3] = on as u8;
    f[4..8].copy_from_slice(&input.sticks);
    if press_mode {
        let pr = input.pressure.unwrap_or_else(|| {
            let mut p = [0u8; 12];
            for (k, bit) in PRESSURE_BITS.iter().enumerate() {
                if input.buttons & bit != 0 {
                    p[k] = 0xff;
                }
            }
            p
        });
        f[8..20].copy_from_slice(&pr);
    }
    f
}

const TAG: u32 = u32::from_le_bytes(*b"PAD1");

/// Single player (no multitap slot ever used): "PAD1", exactly as
/// before co-op, so those snapshots stay byte for byte the same. With the
/// multitap used: "PAD2", the same then its three slots.
const TAG2: u32 = u32::from_le_bytes(*b"PAD2");

fn save_port(w: &mut Writer, p: &Port) {
    w.bool(p.open);
    w.u32(p.dma_buf);
    w.bool(p.press_mode);
    w.i32(p.main_mode);
    let i = p.input.0;
    w.bool(i.connected);
    w.u16(i.buttons);
    w.buf.extend_from_slice(&i.sticks);
    match i.pressure {
        Some(pr) => {
            w.bool(true);
            w.buf.extend_from_slice(&pr);
        }
        None => w.bool(false),
    }
    w.buf.extend_from_slice(&p.actuator);
    w.bool(p.actuator_changed);
}

fn load_port(r: &mut Reader<'_>, p: &mut Port) -> Result<(), SnapError> {
    p.open = r.bool()?;
    p.dma_buf = r.u32()?;
    p.press_mode = r.bool()?;
    p.main_mode = r.i32()?;
    let connected = r.bool()?;
    let buttons = r.u16()?;
    let mut sticks = [0; 4];
    for b in &mut sticks {
        *b = r.u8()?;
    }
    let pressure = if r.bool()? {
        let mut pr = [0; 12];
        for b in &mut pr {
            *b = r.u8()?;
        }
        Some(pr)
    } else {
        None
    };
    p.input = PadInputSnap(PadInput {
        connected,
        buttons,
        sticks,
        pressure,
    });
    for b in &mut p.actuator {
        *b = r.u8()?;
    }
    p.actuator_changed = r.bool()?;
    Ok(())
}

impl Snapshot for Pads {
    fn save(&self, w: &mut Writer) {
        let tap = self.tap_used();
        w.section(if tap { TAG2 } else { TAG });
        w.bool(self.inited);
        for p in &self.ports {
            save_port(w, p);
        }
        if tap {
            for p in &self.tap {
                save_port(w, p);
            }
        }
    }

    fn load(r: &mut Reader<'_>) -> Result<Self, SnapError> {
        let tag = r.u32()?;
        if tag != TAG && tag != TAG2 {
            return Err(SnapError::Section { expected: TAG, found: tag });
        }
        let mut s = Pads {
            inited: r.bool()?,
            ..Pads::default()
        };
        for p in &mut s.ports {
            load_port(r, p)?;
        }
        if tag == TAG2 {
            for p in &mut s.tap {
                load_port(r, p)?;
            }
        } else {
            // The game opens every socket together at boot; slots saved
            // without a controller were open as port 1 was.
            for p in &mut s.tap {
                p.open = s.ports[0].open;
            }
        }
        Ok(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mem::PagedMem;

    #[test]
    fn multitap_slots_empty_until_plugged_and_snapshot_compatible() {
        let mut pads = Pads::new();
        pads.init();
        for slot in 0..4 {
            pads.port_open(0, slot, 0x1000);
        }
        assert_eq!(pads.get_state(0, 1), STATE_DISCONN);
        // Single player saves exactly the old "PAD1" layout.
        let mut w = Writer::new();
        pads.save(&mut w);
        assert_eq!(&w.buf[..4], b"PAD1");
        let back = Pads::load(&mut Reader::new(&w.buf)).unwrap();
        assert_eq!(back, pads);
        // Player 2 plugged in: slot B is live and saved ("PAD2").
        pads.set_player_input(1, PadInput { buttons: 0x4000, ..Default::default() });
        assert_eq!(pads.get_state(0, 1), STATE_STABLE);
        let mut w = Writer::new();
        pads.save(&mut w);
        assert_eq!(&w.buf[..4], b"PAD2");
        assert_eq!(Pads::load(&mut Reader::new(&w.buf)).unwrap(), pads);
        pads.unplug_tap();
        assert_eq!(pads.get_state(0, 1), STATE_DISCONN);
    }

    #[test]
    fn pad_read_handshake_reaches_pressure_mode() {
        // The sequence classPAD::pad_read makes.
        let mut pads = Pads::new();
        assert_eq!(pads.init(), 1);
        assert_eq!(pads.port_open(0, 0, 0x55_0000), 1);
        assert_eq!(pads.get_state(0, 0), STATE_STABLE);
        assert_eq!(pads.info_mode(0, 0, MODE_CUR_ID, 0), 7);
        assert_eq!(pads.info_mode(0, 0, MODE_CUR_EXID, 0), 7);
        assert_eq!(pads.get_req_state(0, 0), REQ_COMPLETE);
        assert_eq!(pads.info_press_mode(0, 0), 1);
        assert_eq!(pads.enter_press_mode(0, 0), 1);
        assert_eq!(pads.get_state(1, 0), STATE_DISCONN, "port 1 not opened");
    }

    #[test]
    fn frame_layout() {
        let mut pads = Pads::new();
        pads.port_open(0, 0, 0);
        pads.enter_press_mode(0, 0);
        pads.set_input(
            0,
            PadInput {
                buttons: 0x4000 | 0x0010, // cross + up
                sticks: [1, 2, 3, 4],
                ..PadInput::default()
            },
        );
        let mut m = PagedMem::new();
        assert_eq!(pads.read(&mut m, 0, 0, 0x100), 32);
        let mut f = [0; 32];
        m.read_bytes(0x100, &mut f);
        assert_eq!(f[1], 0x79);
        // classPAD::data_read: on = ((rdata[2] << 8) | rdata[3]) ^ 0xffff.
        let on = ((u16::from(f[2]) << 8) | u16::from(f[3])) ^ 0xffff;
        assert_eq!(on, 0x4010);
        assert_eq!(&f[4..8], &[1, 2, 3, 4]);
        assert_eq!(f[8 + 2], 0xff, "up pressure");
        assert_eq!(f[8 + 6], 0xff, "cross pressure");
        assert_eq!(f[8], 0);
    }

    #[test]
    fn disconnected_reads_zero() {
        let mut pads = Pads::new();
        pads.port_open(0, 0, 0);
        pads.set_input(
            0,
            PadInput {
                connected: false,
                ..PadInput::default()
            },
        );
        let mut m = PagedMem::new();
        assert_eq!(pads.get_state(0, 0), STATE_DISCONN);
        assert_eq!(pads.read(&mut m, 0, 0, 0x100), 0);
    }

    #[test]
    fn rumble_is_output() {
        let mut pads = Pads::new();
        pads.port_open(0, 0, 0);
        let mut m = PagedMem::new();
        m.write_bytes(0x200, &[1, 0x80, 0xff, 0xff, 0xff, 0xff]);
        assert_eq!(pads.set_act_direct(&mut m, 0, 0, 0x200), 1);
        assert_eq!(
            pads.take_rumble(),
            vec![(0, [1, 0x80, 0xff, 0xff, 0xff, 0xff])]
        );
        pads.set_act_direct(&mut m, 0, 0, 0x200);
        assert!(
            pads.take_rumble().is_empty(),
            "unchanged data is not repeated"
        );
    }

    #[test]
    fn snapshot_round_trip() {
        let mut pads = Pads::new();
        pads.port_open(1, 0, 0x1234);
        pads.enter_press_mode(1, 0);
        pads.set_input(
            1,
            PadInput {
                buttons: 7,
                pressure: Some([9; 12]),
                ..PadInput::default()
            },
        );
        assert_eq!(Pads::from_bytes(&pads.to_bytes()).unwrap(), pads);
    }
}
