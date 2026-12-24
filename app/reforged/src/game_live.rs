//! The newest input for a picture drawn between two game steps
//! (`crate::live_input`), and what is pending of the mouse.

use super::*;
use crate::live_input::Shaped;

/// Everybody's newest input on this PC.
#[derive(Clone, Copy)]
pub(super) struct LivePads {
    pub first: Shaped,
    /// Player 1's in the step after, with everything held as it is.
    pub then: Shaped,
    /// Local co-op's players 2 to 4 (`None`: nobody's pad there).
    pub seats: [Option<sor_platform::pad::PadInput>; 4],
}

impl super::Game {
    /// What the next game step would get if it ran now, or none where
    /// pictures between steps do not run the game ahead: menus, the PC's
    /// own screens, online (the session has its own). Uses nothing up.
    pub(super) fn live_pad(&mut self) -> Option<LivePads> {
        let menu = self.menus.active(self.ticks);
        if menu
            || self.online.is_some()
            || self.settings.open
            || self.hold_pad
            || self.maker.up()
            || self.browser.active
            || self.start_card.active()
            || self.recap.active()
            || self.travel_menu.active()
            || self.coop_menu.as_ref().is_some_and(|c| c.open || c.trial_picking())
        {
            return None;
        }
        // While a step runs, its input is taken: this is the next one's.
        let (frames, lock) = match self.game_step.running() {
            Some((f, lock)) => (f + 1, lock),
            None => (self.boot.frames as u64, self.boot.machine()?.lock_out),
        };
        let locked = lock.is_some_and(|l| l.held);
        self.gamepads.poll();
        let mut state = self.gamepads.peek();
        let gyro = self.gamepads.gyro_look(locked);
        if let Some(s) = state.as_mut() {
            self.live.see(s.buttons, gyro);
            s.buttons = self.live.taps.peek(s.buttons);
        }
        // Co-op seats, as the tick hands them out: with the assign screen's,
        // the keyboard and mouse may be another player's, or player 1's only.
        let assign = self.gamepads.assign;
        let kb_seat = assign.and_then(|a| a.iter().position(|d| *d == Some(crate::gamepad::Device::Keyboard)));
        let (mut pad, look, switch) = self.controls.peek(if assign.is_some() && kb_seat.is_some() { None } else { state });
        let mut seats = [None; 4];
        if let Some(k) = kb_seat.filter(|&k| k > 0) {
            seats[k] = Some(pad);
            pad = crate::input::pad_from_state(state.unwrap_or_default());
        }
        for k in 1..4 {
            if let Some(now) = self.gamepads.seat_state(k) {
                seats[k] = Some(crate::input::pad_from_state(self.live.seat_taps[k].picture(now)));
            }
        }
        // VR controllers, as the tick merges them (parries wait for it).
        let mut snap = self.vr_snap;
        if let Some(v) = self.vr.as_ref().filter(|v| v.running()) {
            let vp = v.peek_pad();
            crate::vr_hands::merge(&vp, &mut self.vr_pulse.clone(), &mut pad);
            snap += vp.snap;
        }
        // A perf test's scripted presses, as the tick adds them; the hand
        // moves half way between two steps.
        let early = self.tick_slot.is_some_and(|t| t.elapsed() < std::time::Duration::from_micros(8_333));
        if let Some(t) = self.perf_test.as_ref().filter(|t| t.phase == 1) {
            let f = frames.saturating_sub(t.start_frame).saturating_sub(early as u64);
            for &(at, b) in &t.presses {
                if (at..at + 6).contains(&f) {
                    pad.buttons |= b;
                }
            }
            for &(from, to, x) in &t.turns {
                if (from..to).contains(&f) {
                    pad.sticks[0] = x;
                }
            }
            for &(from, to, y) in &t.moves {
                if (from..to).contains(&f) {
                    pad.sticks[3] = y;
                }
            }
        }
        // The play test's presses, as the tick adds them.
        if let Some(t) = self.play_test.as_ref() {
            t.peek(&mut pad);
        }
        // Pausing, the map and skipping a scene wait for the real step.
        pad.buttons &= !(btn::START | btn::SELECT);
        let raw = Raw {
            pad,
            look,
            gyro: if locked { (0.0, 0.0) } else { self.live.gyro() },
            switch,
            lock_tap: self.controls.pad_lock_toggle.is_some_and(|b| self.gamepads.held(b)),
            snap: if self.controls.orbit_camera { snap } else { 0.0 },
            lock,
            menu,
            captured: self.controls.captured,
            own_mouse: self.device.is_none(),
        };
        let [first, then] = Live::peek_two(&self.shaper, &ShapeOptions::of(&self.controls, self.controls.orbit_camera), &raw);
        Some(LivePads { first, then, seats })
    }
}
