//! One player's input for one frame, as sent over the network.

use serde::{Deserialize, Serialize};
use sor_machine::trial::ask;
use sor_machine::{coop, parry, CamMouse, Machine, OrbitIn};
use sor_platform::pad::PadInput;

/// `flags` bits.
pub const PRESENT: u8 = 1;
/// The host's orbit camera input is in `orbit`.
pub const ORBIT: u8 = 2;
/// The host's mouse look is in `mouse`.
pub const MOUSE: u8 = 4;
/// First-person view on (orbit camera mode).
pub const FIRST_PERSON: u8 = 8;
/// Skip the running cutscene (Start held, as offline).
pub const SKIP: u8 = 16;
/// The host's parry timing (`sor_machine::parry::Timing`), two bits up
/// from here.
pub const PARRY_SHIFT: u32 = 5;

/// A player's whole say in one frame. Small and plain: it goes out every
/// frame (GGRS delta-encodes it).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct NetInput {
    pub flags: u8,
    /// libpad layout, active high.
    pub buttons: u16,
    /// Right X, right Y, left X, left Y (0x80 centred).
    pub sticks: [u8; 4],
    /// Buttons held by a latch (lock-on / crouch toggles), so the crowd
    /// meter knows they are not held by hand.
    pub latched: u32,
    /// Orbit camera turn: yaw, pitch, stick yaw, stick pitch (host only:
    /// the camera is shared).
    pub orbit: [f32; 4],
    /// Mouse look: yaw step, pitch stick value (host only).
    pub mouse: (i32, i16),
    /// What the player asks of Gladiator's Trial's pick card
    /// (`sor_machine::trial::ask`; 0 = nothing).
    pub ask: u16,
}

/// A plugged-in pad with nothing pressed (what GGRS uses before a
/// player's first input arrives).
impl Default for NetInput {
    fn default() -> Self {
        NetInput { flags: PRESENT, buttons: 0, sticks: [0x80; 4], latched: 0, orbit: [0.0; 4], mouse: (0, 0), ask: 0 }
    }
}

impl NetInput {
    /// Nobody there: an unplugged pad (a seat kept for a player who
    /// dropped out).
    pub fn away() -> NetInput {
        NetInput { flags: 0, ..NetInput::default() }
    }

    /// A plain pad state.
    pub fn pad(p: &PadInput) -> NetInput {
        NetInput {
            flags: if p.connected { PRESENT } else { 0 },
            buttons: p.buttons,
            sticks: p.sticks,
            latched: 0,
            orbit: [0.0; 4],
            mouse: (0, 0),
            ask: 0,
        }
    }

    /// The pad as the game gets it.
    pub fn pad_input(&self) -> PadInput {
        PadInput {
            connected: self.flags & PRESENT != 0,
            buttons: self.buttons,
            sticks: if self.flags & PRESENT != 0 { self.sticks } else { [0x80; 4] },
            pressure: None,
        }
    }

    /// Adds the camera and latches the host's frame carries.
    pub fn with_host(mut self, m: &Machine) -> NetInput {
        if let Some(o) = m.orbit {
            self.flags |= ORBIT;
            self.orbit = [o.yaw, o.pitch, o.stick_yaw, o.stick_pitch];
        }
        if let Some(c) = m.cam_mouse {
            self.flags |= MOUSE;
            self.mouse = (c.yaw, c.pitch);
        }
        if m.first_person {
            self.flags |= FIRST_PERSON;
        }
        if m.skip_event {
            self.flags |= SKIP;
        }
        self.flags |= (parry::global().setting() as u8 & 3) << PARRY_SHIFT;
        self.latched = m.crowd_latched;
        self
    }
}

/// Start, in [`PadInput::buttons`].
const START: u16 = 0x0800;

/// Puts every player's input into the machine for the next frame: player
/// 1 on port 1 (with the shared camera), the others on the multitap.
/// `inputs[k]` is player k+1's; `None` = not playing (unplugged).
///
/// The first player who is there leads: the camera is theirs and, when
/// player 1 (the first host) has left, so are the pause menu and every
/// other choice the game reads from port 1.
pub fn apply(m: &mut Machine, inputs: &[Option<NetInput>]) {
    let here = |i: &Option<NetInput>| i.is_some_and(|i| i.flags & PRESENT != 0);
    let lead = inputs.iter().position(here).unwrap_or(0);
    let host = inputs.get(lead).copied().flatten().unwrap_or_default();
    let mut pad = host.pad_input();
    if lead != 0 && !coop::lead_has_pad1(m, crate::session::away_mask(inputs)) {
        // Player 1's character stands still; Start still pauses.
        pad.buttons &= START;
        pad.sticks = [0x80; 4];
    }
    m.plat.pads.set_input(0, pad);
    m.camera_shared = true;
    m.orbit = (host.flags & ORBIT != 0).then(|| OrbitIn {
        yaw: host.orbit[0],
        pitch: host.orbit[1],
        stick_yaw: host.orbit[2],
        stick_pitch: host.orbit[3],
    });
    m.cam_mouse = (host.flags & MOUSE != 0).then_some(CamMouse { yaw: host.mouse.0, pitch: host.mouse.1 });
    m.first_person = host.flags & FIRST_PERSON != 0;
    m.skip_event = host.flags & SKIP != 0;
    m.crowd_latched = host.latched;
    parry::global().set_session(Some(parry::Timing::from_u32((host.flags >> PARRY_SHIFT & 3) as u32)));
    for (k, a) in m.trial_asks.iter_mut().enumerate() {
        *a = match inputs.get(k) {
            None => 0,
            Some(Some(i)) if i.flags & PRESENT != 0 => i.ask,
            Some(_) => ask::AWAY,
        };
    }
    for (k, i) in inputs.iter().enumerate().skip(1) {
        let mut p = i.map(|i| i.pad_input()).unwrap_or_default();
        if i.is_none() {
            p.connected = false;
        }
        m.plat.pads.set_player_input(k, p);
    }
}
