//! Sony controllers over raw HID: DualSense, DualSense Edge and
//! DualShock 4, on USB and Bluetooth.
//!
//! Windows' own controller APIs give these pads buttons and sticks only,
//! so for gyro, adaptive triggers, the lightbar and proper rumble the game
//! talks to them directly, the way Steam and the Linux `hid-playstation`
//! driver do. The report layouts below follow that driver (and the
//! community's DualSense notes for the trigger effects).
//!
//! This file is the protocol: parsing input reports, building output
//! reports, CRC, calibration. [`super::hid`] owns the devices and threads.

/// Sony's USB vendor id.
pub const VENDOR: u16 = 0x054c;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Model {
    DualSense,
    DualSenseEdge,
    DualShock4,
}

impl Model {
    pub fn from_product(pid: u16) -> Option<Model> {
        match pid {
            0x0ce6 => Some(Model::DualSense),
            0x0df2 => Some(Model::DualSenseEdge),
            0x05c4 | 0x09cc | 0x0ba0 => Some(Model::DualShock4),
            _ => None,
        }
    }

    pub fn is_dualsense(self) -> bool {
        matches!(self, Model::DualSense | Model::DualSenseEdge)
    }

    pub fn name(self) -> &'static str {
        match self {
            Model::DualSense => "DualSense",
            Model::DualSenseEdge => "DualSense Edge",
            Model::DualShock4 => "DualShock 4",
        }
    }
}

/// Buttons, by position, as bits of [`Input::buttons`].
pub mod b {
    pub const SOUTH: u32 = 1 << 0; // Cross
    pub const EAST: u32 = 1 << 1; // Circle
    pub const WEST: u32 = 1 << 2; // Square
    pub const NORTH: u32 = 1 << 3; // Triangle
    pub const L1: u32 = 1 << 4;
    pub const R1: u32 = 1 << 5;
    pub const L2: u32 = 1 << 6;
    pub const R2: u32 = 1 << 7;
    pub const SELECT: u32 = 1 << 8; // Create / Share
    pub const START: u32 = 1 << 9; // Options
    pub const L3: u32 = 1 << 10;
    pub const R3: u32 = 1 << 11;
    pub const HOME: u32 = 1 << 12; // PS
    pub const TOUCH: u32 = 1 << 13; // touchpad click
    pub const MUTE: u32 = 1 << 14;
    pub const UP: u32 = 1 << 15;
    pub const DOWN: u32 = 1 << 16;
    pub const LEFT: u32 = 1 << 17;
    pub const RIGHT: u32 = 1 << 18;
}

/// One input report, decoded.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Input {
    pub buttons: u32,
    /// Sticks, -1..1, right and down positive (raw, no dead zone).
    pub left: (f32, f32),
    pub right: (f32, f32),
    /// Analog triggers, 0..1.
    pub l2: f32,
    pub r2: f32,
    /// Raw gyro (pitch, yaw, roll) and accelerometer, before calibration.
    pub gyro: [i16; 3],
    pub accel: [i16; 3],
    /// A finger is on the touchpad.
    pub touching: bool,
    /// The report carried motion data (Bluetooth sends a short report
    /// with none until the pad is switched to full reports).
    pub motion: bool,
}

fn stick(v: u8) -> f32 {
    ((v as f32 - 128.0) / 127.0).clamp(-1.0, 1.0)
}

fn le16(b: &[u8], i: usize) -> i16 {
    i16::from_le_bytes([b[i], b[i + 1]])
}

fn hat(h: u8) -> u32 {
    use b::*;
    match h & 0x0f {
        0 => UP,
        1 => UP | RIGHT,
        2 => RIGHT,
        3 => DOWN | RIGHT,
        4 => DOWN,
        5 => DOWN | LEFT,
        6 => LEFT,
        7 => UP | LEFT,
        _ => 0,
    }
}

/// The face, shoulder and system buttons of both pads: hat in the low
/// nibble of `b0`, then the same bit order on DualSense and DualShock 4.
fn buttons(b0: u8, b1: u8, b2: u8) -> u32 {
    use b::*;
    let mut o = hat(b0);
    let bit = |byte: u8, m: u8, out: u32| if byte & m != 0 { out } else { 0 };
    o |= bit(b0, 0x10, WEST) | bit(b0, 0x20, SOUTH) | bit(b0, 0x40, EAST) | bit(b0, 0x80, NORTH);
    o |= bit(b1, 0x01, L1) | bit(b1, 0x02, R1) | bit(b1, 0x04, L2) | bit(b1, 0x08, R2);
    o |= bit(b1, 0x10, SELECT) | bit(b1, 0x20, START) | bit(b1, 0x40, L3) | bit(b1, 0x80, R3);
    o |= bit(b2, 0x01, HOME) | bit(b2, 0x02, TOUCH);
    o
}

/// Decodes an input report (`r[0]` is the report id). `None` for reports
/// that are not pad state.
pub fn parse(model: Model, r: &[u8]) -> Option<Input> {
    if r.is_empty() {
        return None;
    }
    if model.is_dualsense() {
        match r[0] {
            // USB (64 bytes) and Bluetooth full report (78 bytes, two
            // bytes later).
            0x01 if r.len() >= 64 => Some(dualsense(&r[1..])),
            0x31 if r.len() >= 78 => Some(dualsense(&r[2..])),
            // Bluetooth simple report: sticks, buttons, triggers only.
            0x01 if r.len() >= 10 => Some(simple(r)),
            _ => None,
        }
    } else {
        match r[0] {
            0x01 if r.len() >= 64 => Some(dualshock4(&r[1..])),
            0x11 if r.len() >= 78 => Some(dualshock4(&r[3..])),
            0x01 if r.len() >= 10 => Some(simple(r)),
            _ => None,
        }
    }
}

/// `dualsense_input_report` (after the report id / Bluetooth header).
fn dualsense(d: &[u8]) -> Input {
    let mut i = Input {
        left: (stick(d[0]), stick(d[1])),
        right: (stick(d[2]), stick(d[3])),
        l2: d[4] as f32 / 255.0,
        r2: d[5] as f32 / 255.0,
        buttons: buttons(d[7], d[8], d[9]),
        motion: true,
        ..Input::default()
    };
    if d[9] & 0x04 != 0 {
        i.buttons |= b::MUTE;
    }
    for k in 0..3 {
        i.gyro[k] = le16(d, 15 + 2 * k);
        i.accel[k] = le16(d, 21 + 2 * k);
    }
    // First touch point: bit 7 of its contact byte is set when lifted.
    i.touching = d[32] & 0x80 == 0;
    i
}

/// `dualshock4_input_report_common`.
fn dualshock4(d: &[u8]) -> Input {
    let mut i = Input {
        left: (stick(d[0]), stick(d[1])),
        right: (stick(d[2]), stick(d[3])),
        buttons: buttons(d[4], d[5], d[6]),
        l2: d[7] as f32 / 255.0,
        r2: d[8] as f32 / 255.0,
        motion: true,
        ..Input::default()
    };
    for k in 0..3 {
        i.gyro[k] = le16(d, 12 + 2 * k);
        i.accel[k] = le16(d, 18 + 2 * k);
    }
    // USB: touch data follows at 33 (one report), first contact at 34.
    i.touching = d.len() > 34 && d[34] & 0x80 == 0;
    i
}

/// Bluetooth simple report (DualSense and DualShock 4 alike).
fn simple(r: &[u8]) -> Input {
    Input {
        left: (stick(r[1]), stick(r[2])),
        right: (stick(r[3]), stick(r[4])),
        buttons: buttons(r[5], r[6], r[7]),
        l2: r[8] as f32 / 255.0,
        r2: r[9] as f32 / 255.0,
        ..Input::default()
    }
}

/// Gyro calibration from the pad's feature report.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Calib {
    /// Raw zero per axis.
    pub bias: [i16; 3],
    /// Degrees per second per raw unit, per axis.
    pub scale: [f32; 3],
}

impl Default for Calib {
    /// About 16.4 raw units per degree a second, the sensor's usual range.
    fn default() -> Self {
        Calib { bias: [0; 3], scale: [1.0 / 16.384; 3] }
    }
}

impl Calib {
    /// Feature report 0x05 (DualSense; DualShock 4 on Bluetooth) or 0x02
    /// (DualShock 4 on USB, whose plus / minus pairs are ordered
    /// differently).
    pub fn parse(r: &[u8], ds4_usb: bool) -> Option<Calib> {
        if r.len() < 23 {
            return None;
        }
        let g = |i| le16(r, i) as i32;
        let bias = [g(1), g(3), g(5)];
        let (pp, pm, yp, ym, rp, rm) = if ds4_usb {
            (g(7), g(13), g(9), g(15), g(11), g(17))
        } else {
            (g(7), g(9), g(11), g(13), g(15), g(17))
        };
        let speed = (g(19) + g(21)) as f32;
        let axis = |plus: i32, minus: i32, b: i32| {
            let span = ((plus - b).abs() + (minus - b).abs()) as f32;
            if span < 100.0 || speed <= 0.0 {
                None
            } else {
                Some(speed / span)
            }
        };
        let scale = [axis(pp, pm, bias[0])?, axis(yp, ym, bias[1])?, axis(rp, rm, bias[2])?];
        // A pad with no factory data reads all zeros or all ones.
        if scale.iter().any(|s| !(0.01..=1.0).contains(s)) {
            return None;
        }
        Some(Calib { bias: [bias[0] as i16, bias[1] as i16, bias[2] as i16], scale })
    }

    /// Degrees a second (pitch, yaw, roll).
    pub fn apply(&self, raw: [i16; 3]) -> [f32; 3] {
        let mut o = [0.0; 3];
        for k in 0..3 {
            o[k] = (raw[k] as i32 - self.bias[k] as i32) as f32 * self.scale[k];
        }
        o
    }
}

/// An adaptive trigger effect (DualSense). Positions are zones 0-9 along
/// the trigger's travel; strengths 1-8.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Trigger {
    #[default]
    Off,
    /// Even resistance from `start` to the end.
    Feedback { start: u8, strength: u8 },
    /// A stiff section that gives way with a click (`start` 2-7, `end`
    /// past it), like a trigger's break.
    Weapon { start: u8, end: u8, strength: u8 },
    /// The trigger shakes from `start` on.
    Vibrate { start: u8, amplitude: u8, freq: u8 },
}

impl Trigger {
    /// The 11 bytes of a trigger block (mode, then 10 parameters).
    pub fn bytes(self) -> [u8; 11] {
        let mut d = [0u8; 11];
        let zones = |start: u8, val: u8| {
            let mut z = 0u32;
            let mut act = 0u16;
            for i in start.min(9)..10 {
                z |= ((val & 7) as u32) << (3 * i);
                act |= 1 << i;
            }
            (act, z)
        };
        match self {
            Trigger::Off => d[0] = 0x05,
            Trigger::Feedback { start, strength } => {
                let (act, z) = zones(start, strength.clamp(1, 8) - 1);
                d[0] = 0x21;
                d[1..3].copy_from_slice(&act.to_le_bytes());
                d[3..7].copy_from_slice(&z.to_le_bytes());
            }
            Trigger::Weapon { start, end, strength } => {
                let s = start.clamp(2, 7);
                let e = end.clamp(s + 1, 8);
                let zones: u16 = (1 << s) | (1 << e);
                d[0] = 0x25;
                d[1..3].copy_from_slice(&zones.to_le_bytes());
                d[3] = strength.clamp(1, 8) - 1;
            }
            Trigger::Vibrate { start, amplitude, freq } => {
                let (act, z) = zones(start, amplitude.clamp(1, 8) - 1);
                d[0] = 0x26;
                d[1..3].copy_from_slice(&act.to_le_bytes());
                d[3..7].copy_from_slice(&z.to_le_bytes());
                d[9] = freq.max(1);
            }
        }
        d
    }
}

/// What to send to the pad.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Output {
    /// Rumble: the strong (left, low) and weak (right, high) motor, 0-255.
    pub strong: u8,
    pub weak: u8,
    /// Adaptive triggers (DualSense only).
    pub l2: Trigger,
    pub r2: Trigger,
    pub lightbar: [u8; 3],
    /// DualSense player lights (bits 0-4).
    pub player_leds: u8,
    /// Rumble through the voice coils' audio channels instead (DualSense
    /// on USB with HD haptics): the compatible rumble is left off.
    pub audio_haptics: bool,
}

/// Standard CRC-32 (IEEE), as Bluetooth reports carry.
pub fn crc32(parts: &[&[u8]]) -> u32 {
    let mut c = 0xffff_ffffu32;
    for p in parts {
        for &byte in *p {
            c ^= byte as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 { (c >> 1) ^ 0xedb8_8320 } else { c >> 1 };
            }
        }
    }
    !c
}

/// DualSense `dualsense_output_report_common` (47 bytes).
fn ds_common(o: &Output, vib_v2: bool) -> [u8; 47] {
    let mut c = [0u8; 47];
    // Flag 0: haptics select (the motors' emulation) + both triggers.
    c[0] = 0x02 | 0x04 | 0x08;
    if !o.audio_haptics && !vib_v2 {
        c[0] |= 0x01; // compatible vibration (older firmware)
    }
    // Flag 1: lightbar and player lights.
    c[1] = 0x04 | 0x10;
    if !o.audio_haptics {
        c[2] = o.weak;
        c[3] = o.strong;
    }
    c[10..21].copy_from_slice(&o.r2.bytes());
    c[21..32].copy_from_slice(&o.l2.bytes());
    if !o.audio_haptics && vib_v2 {
        c[38] |= 0x04; // compatible vibration 2 (firmware 2.24 and later)
    }
    c[43] = o.player_leds & 0x1f;
    c[44..47].copy_from_slice(&o.lightbar);
    c
}

/// Builds the output report. `bt`: Bluetooth (with sequence and CRC).
pub fn output(model: Model, bt: bool, seq: u8, vib_v2: bool, o: &Output) -> Vec<u8> {
    if model.is_dualsense() {
        let c = ds_common(o, vib_v2);
        if bt {
            let mut r = vec![0u8; 78];
            r[0] = 0x31;
            r[1] = (seq & 0x0f) << 4;
            r[2] = 0x10;
            r[3..50].copy_from_slice(&c);
            let crc = crc32(&[&[0xa2], &r[..74]]);
            r[74..78].copy_from_slice(&crc.to_le_bytes());
            r
        } else {
            let mut r = vec![0u8; 48];
            r[0] = 0x02;
            r[1..48].copy_from_slice(&c);
            r
        }
    } else {
        // DualShock 4: rumble and lightbar.
        let mut c = [0u8; 11];
        c[0] = 0x01 | 0x02; // motor, lightbar
        c[3] = o.weak;
        c[4] = o.strong;
        c[5..8].copy_from_slice(&o.lightbar);
        if bt {
            let mut r = vec![0u8; 78];
            r[0] = 0x11;
            r[1] = 0xc0; // HID + CRC
            r[3..14].copy_from_slice(&c);
            let crc = crc32(&[&[0xa2], &r[..74]]);
            r[74..78].copy_from_slice(&crc.to_le_bytes());
            r
        } else {
            let mut r = vec![0u8; 32];
            r[0] = 0x05;
            r[1..12].copy_from_slice(&c);
            r
        }
    }
}

/// DualSense firmware info (feature report 0x20): true when the firmware
/// wants the newer compatible-vibration flag (update version 2.24+).
pub fn vibration_v2(r: &[u8]) -> bool {
    r.len() >= 46 && u16::from_le_bytes([r[44], r[45]]) >= 0x0224
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc_matches_the_standard() {
        assert_eq!(crc32(&[b"123456789"]), 0xcbf4_3926);
        assert_eq!(crc32(&[b"1234", b"56789"]), 0xcbf4_3926);
    }

    #[test]
    fn dualsense_usb_report() {
        let mut r = [0u8; 64];
        r[0] = 0x01;
        r[1] = 0xff; // LX right
        r[2] = 0x80;
        r[3] = 0x00; // RX left
        r[4] = 0x80;
        r[5] = 0x80; // L2 half
        r[6] = 0xff; // R2 full
        r[8] = 0x20 | 0x02; // cross, hat right
        r[9] = 0x01 | 0x20; // L1, options
        r[10] = 0x01; // PS
        r[16] = 0x10; // gyro pitch = 16
        r[18] = 0xf0;
        r[19] = 0xff; // yaw = -16
        r[33] = 0x80; // no touch
        let i = parse(Model::DualSense, &r).unwrap();
        assert_eq!(i.left.0, 1.0);
        assert_eq!(i.right.0, -1.0);
        assert!((i.l2 - 0.5).abs() < 0.01 && i.r2 == 1.0);
        assert_eq!(i.buttons, b::SOUTH | b::RIGHT | b::L1 | b::START | b::HOME);
        assert_eq!(i.gyro, [16, -16, 0]);
        assert!(!i.touching && i.motion);
    }

    #[test]
    fn bluetooth_reports_shift_by_one() {
        let mut usb = [0u8; 64];
        usb[0] = 0x01;
        usb[1..10].copy_from_slice(&[10, 20, 30, 40, 50, 60, 0, 0x18, 0x02]);
        let mut bt = [0u8; 78];
        bt[0] = 0x31;
        bt[2..64 + 1].copy_from_slice(&usb[1..]);
        assert_eq!(parse(Model::DualSense, &usb), parse(Model::DualSense, &bt));
        // The short report carries buttons but no motion.
        let short = [0x01, 0x80, 0x80, 0x80, 0x80, 0x28, 0, 0, 0, 0xff];
        let s = parse(Model::DualSense, &short).unwrap();
        assert_eq!(s.buttons, b::SOUTH);
        assert!(!s.motion && s.r2 == 1.0);
    }

    #[test]
    fn dualshock4_report() {
        let mut r = [0u8; 64];
        r[0] = 0x01;
        r[1..5].copy_from_slice(&[0x80; 4]);
        r[5] = 0x08 | 0x80; // hat neutral, triangle
        r[6] = 0x02; // R1
        r[8] = 0x40; // L2 analog
        r[13] = 0x05; // gyro pitch = 5
        r[35] = 0x80;
        let i = parse(Model::DualShock4, &r).unwrap();
        assert_eq!(i.buttons, b::NORTH | b::R1);
        assert_eq!(i.gyro[0], 5);
        assert!(i.l2 > 0.24 && i.l2 < 0.26);
    }

    #[test]
    fn calibration() {
        let mut r = [0u8; 41];
        r[0] = 0x05;
        let put = |r: &mut [u8; 41], i: usize, v: i16| r[i..i + 2].copy_from_slice(&v.to_le_bytes());
        put(&mut r, 1, 10); // pitch bias
        for (i, v) in [(7, 8810), (9, -8790), (11, 8800), (13, -8800), (15, 8800), (17, -8800)] {
            put(&mut r, i, v);
        }
        put(&mut r, 19, 540);
        put(&mut r, 21, 540);
        let c = Calib::parse(&r, false).unwrap();
        assert_eq!(c.bias[0], 10);
        let dps = c.apply([10 + 880, 0, 0]);
        assert!((dps[0] - 54.0).abs() < 0.1, "{dps:?}");
        // Blank factory data falls back.
        assert!(Calib::parse(&[0u8; 41], false).is_none());
    }

    #[test]
    fn trigger_blocks() {
        assert_eq!(Trigger::Off.bytes()[0], 0x05);
        let f = Trigger::Feedback { start: 8, strength: 8 }.bytes();
        assert_eq!(f[0], 0x21);
        assert_eq!(u16::from_le_bytes([f[1], f[2]]), 0b11_0000_0000);
        assert_eq!(u32::from_le_bytes([f[3], f[4], f[5], f[6]]), (7 << 24) | (7 << 27));
        let w = Trigger::Weapon { start: 2, end: 5, strength: 4 }.bytes();
        assert_eq!(&w[..4], &[0x25, 0b0010_0100, 0, 3]);
        let v = Trigger::Vibrate { start: 0, amplitude: 1, freq: 40 }.bytes();
        assert_eq!((v[0], v[9]), (0x26, 40));
    }

    #[test]
    fn output_reports() {
        let o = Output { strong: 200, weak: 50, lightbar: [1, 2, 3], ..Output::default() };
        let usb = output(Model::DualSense, false, 0, false, &o);
        assert_eq!(usb.len(), 48);
        assert_eq!((usb[0], usb[1] & 0x01, usb[3], usb[4]), (0x02, 0x01, 50, 200));
        assert_eq!(&usb[45..48], &[1, 2, 3]);
        let v2 = output(Model::DualSense, false, 0, true, &o);
        assert_eq!((v2[1] & 0x01, v2[39] & 0x04), (0, 0x04));
        let bt = output(Model::DualSense, true, 3, false, &o);
        assert_eq!((bt.len(), bt[0], bt[1], bt[2]), (78, 0x31, 0x30, 0x10));
        assert_eq!(&bt[3..50], &usb[1..48]);
        let crc = crc32(&[&[0xa2], &bt[..74]]);
        assert_eq!(&bt[74..], &crc.to_le_bytes());
        // Audio haptics: no compatible rumble at all.
        let a = output(Model::DualSense, false, 0, true, &Output { audio_haptics: true, ..o });
        assert_eq!((a[1] & 0x01, a[3], a[4], a[39] & 0x04), (0, 0, 0, 0));
        let ds4 = output(Model::DualShock4, false, 0, false, &o);
        assert_eq!((ds4.len(), ds4[0], ds4[4], ds4[5], ds4[6]), (32, 0x05, 50, 200, 1));
        let ds4bt = output(Model::DualShock4, true, 0, false, &o);
        assert_eq!((ds4bt[0], ds4bt[1], ds4bt[6], ds4bt[7]), (0x11, 0xc0, 50, 200));
    }
}
