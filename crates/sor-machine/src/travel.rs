//! PC option: the area travel map as a pop-up travel menu.
//!
//! Between some story scenes (mostly Octavianus's, in Rome) the game leaves
//! the area through an event (`classEVENT::event_exit` with event flag
//! 0x200 sets exit mode 5/0) and runs the jump map task
//! (`Jump_map_task_main` 0x30e3b0, object `classJUMP_MAP_TASK`): a 4:3 map
//! of Rome where the player picks where to go next. Which places it offers
//! comes from `JMP_SET_LIST` (0x469df0, picked by the scenario counter
//! 0x552b30): either a free choice (`mSel0` < 0, the cursor starts on the
//! area just left) or a story trip with one place picked for the player.
//!
//! With [`Mode::Menu`] the map task never draws. For a free choice the
//! host draws the game's own map art over the last picture of the area
//! (see `app/reforged/src/travel_menu.rs`); its answer goes back into the task
//! exactly where the map's own pick would (`mCur`, then the step that hands
//! over to `chain_to_game`), so the game's own jump code does the rest.
//! "Stay" is the area just left: the map's cursor starts there and picking
//! it takes the player back. A story trip goes on at once (no map).
//!
//! In the hub ([`here`]: an area the map offers as a free choice at this
//! point of the story, while playing with nothing else going on) the host
//! can open the map itself; [`go`] then leaves the way the game leaves for
//! its map (exit mode 5/0) and the task picks the place at once.
//!
//! [`Mode::Original`] installs a hook that does nothing: the original map.

use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

use crate::hooks::{Call, CallHook, HookCx};
use sor_sim::guest::Guest;

/// `classJUMP_MAP_TASK::task_init` / `move_main` / `trans`.
const TASK_INIT: u32 = 0x0030_e1c0;
const MOVE_MAIN: u32 = 0x0030_dd90;
const TRANS: u32 = 0x0030_d740;

/// `classJUMP_MAP_TASK` fields.
const RNO1: u32 = 1;
const RNO2: u32 = 2;
const P_AREA: u32 = 0x10;
const SEL0: u32 = 0x14;
const SEL1: u32 = 0x15;
const CUR: u32 = 0x1a;
const NUM: u32 = 0x1c;

/// `JMP_SET_LIST` rows (12 bytes: progress u32, area list ptr, sel0,
/// sel1), ended by a null list.
const SET_LIST: u32 = 0x0046_9df0;
/// `classSAVEDATA` scenario counter (what `move_init` compares).
const SCENARIO: u32 = 0x0055_2b30;
/// `JMP_AREA` rows: area u16, door u8, u8, name/sprite no u16, player
/// kind u8, scene i8; ended by area 4095 (`NUM` holds the count).
const AREA_ROW: u32 = 8;
/// `Global` current area (the one being left).
const AREA_NO: u32 = 0x004b_e2e8;
/// `classAREA` flags word 2: 0x800000 = the game is paused (`move_main`
/// does nothing then).
const AREA_FLAGS2: u32 = 0x004e_a170;
/// `se_call` and the map's "place chosen" sound.
const SE_CALL: u32 = 0x0022_ba60;
const SE_CHOSEN: u64 = 0x115_0c00;

/// What the travel map is (F1 > Game > Travel map).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum Mode {
    /// A 16:9 pop-up menu listing the places (the default).
    #[default]
    Menu,
    /// The game's own map screen.
    Original,
}

impl Mode {
    pub fn parse(s: &str) -> Option<Mode> {
        match s.trim().to_ascii_lowercase().as_str() {
            "menu" | "on" | "1" | "true" | "pc" | "new" => Some(Mode::Menu),
            "original" | "map" | "off" | "0" | "false" => Some(Mode::Original),
            _ => None,
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Mode::Menu => "menu",
            Mode::Original => "original",
        }
    }
}

static MODE: AtomicU8 = AtomicU8::new(0);

/// Read at every call, so F1 changes it at once (a map already on screen
/// stays what it is).
pub fn set_mode(m: Mode) {
    MODE.store(m as u8, Ordering::Relaxed);
}

pub fn mode() -> Mode {
    if MODE.load(Ordering::Relaxed) == 1 {
        Mode::Original
    } else {
        Mode::Menu
    }
}

/// One place the menu offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    /// Hex area number.
    pub area: u16,
    /// The map's name number (sprite and message number).
    pub name_no: u16,
    /// What the menu shows.
    pub name: String,
    /// The area being left ("stay where you are").
    pub here: bool,
}

/// A free choice waiting for the player.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub places: Vec<Place>,
    /// Where the map's cursor starts (the area left, when it is listed).
    pub cursor: usize,
}

impl Request {
    /// The place "stay" picks: the area being left, if listed.
    pub fn stay(&self) -> Option<usize> {
        self.places.iter().position(|p| p.here)
    }
}

/// The player's answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Go(usize),
    /// Back / Start / Esc: back to the area left.
    Stay,
}

#[derive(Debug, Default)]
pub struct Ctl {
    /// The jump map task is up with a free choice in menu mode: the host
    /// keeps the area's last picture on screen.
    pub hold: bool,
    /// Set when the menu should show (cleared when answered).
    pub open: Option<Request>,
    /// The host's answer, taken by the hook on the next game frame.
    pub answer: Option<Answer>,
    /// Log lines for the host to print.
    pub notes: Vec<String>,
    /// A trip picked on the map opened in the hub ([`here`] / [`go`]):
    /// the area the jump map task picks at once when it starts.
    pub pending: Option<u16>,
}

pub type Handle = Arc<Mutex<Ctl>>;

/// The places' names by the map's name number: the English labels of the
/// map's own name sprites (texture sheet `jumpmap00`, placed by the map's
/// label layout: label `no` is layout pattern `no` + 29). Number 6 has no
/// label (an empty sprite). "Aquedust" on the sheet is spelled right here.
pub const NAMES: [&str; 19] = [
    "The Forum",
    "Senate House",
    "Insulae",
    "Antonius' Estate",
    "Temple",
    "Great Arena",
    "",
    "Circus Maximus",
    "Mountain Path",
    "City Gates",
    "Tavern",
    "Aqueduct",
    "Pansa's House",
    "Port of Ostia",
    "City Arena",
    "Northern Arena",
    "Desert Arena",
    "Great Arena",
    "Siracusa",
];

/// The `JMP_SET_LIST` row `move_init` would pick for `scenario`: (area
/// list, sel0, sel1).
pub fn set_for(g: &mut dyn Guest, scenario: u16) -> Option<(u32, i8, i8)> {
    let mut a = SET_LIST;
    let mut pick = None;
    for _ in 0..64 {
        let progress = g.read_u32(a);
        let list = g.read_u32(a + 4);
        if list == 0 {
            break;
        }
        if progress > u32::from(scenario) {
            break;
        }
        pick = Some((list, g.read_u8(a + 8) as i8, g.read_u8(a + 9) as i8));
        a += 12;
    }
    pick
}

/// The name the menu shows for name number `no`.
pub fn place_name(no: u16) -> String {
    match NAMES.get(usize::from(no)) {
        Some(s) if !s.is_empty() => (*s).to_string(),
        _ => format!("Place {no}"),
    }
}

/// The places of the task's area list (`this` + 0x10), as the menu shows
/// them.
fn places(g: &mut dyn Guest, list: u32, num: usize) -> Vec<Place> {
    let here = g.read_u16(AREA_NO);
    (0..num as u32)
        .map(|i| {
            let row = list + i * AREA_ROW;
            let area = g.read_u16(row);
            let name_no = g.read_u16(row + 4);
            Place { area, name_no, name: place_name(name_no), here: area == here }
        })
        .collect()
}

struct Hook {
    ctl: Handle,
}

impl CallHook for Hook {
    fn name(&self) -> &str {
        "travel menu"
    }

    fn addrs(&self) -> Vec<u32> {
        vec![TASK_INIT, MOVE_MAIN, TRANS]
    }

    fn before(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
        if mode() != Mode::Menu {
            return;
        }
        let this = call.int.first().copied().unwrap_or(0) as u32;
        match call.addr {
            TRANS => {
                // No map picture.
                call.ret = Some((0, sor_ps2::Ps2F32::ZERO));
            }
            MOVE_MAIN => {
                call.ret = Some((0, sor_ps2::Ps2F32::ZERO));
                let Ok(mut c) = self.ctl.lock() else { return };
                let g = cx.guest();
                if g.read_u32(AREA_FLAGS2) & 0x80_0000 != 0 {
                    return;
                }
                let rno2 = g.read_u8(this + RNO2);
                if rno2 == 0 {
                    let sel0 = g.read_u8(this + SEL0) as i8;
                    let list = g.read_u32(this + P_AREA);
                    let num = g.read_u16(this + NUM) as usize;
                    if let Some(to) = c.pending.take() {
                        // Picked on the map opened in the hub: no map now.
                        let at = (0..num as u32).find(|&i| g.read_u16(list + i * AREA_ROW) == to);
                        if let Some(i) = at {
                            g.write_u16(this + CUR, i as u16);
                            c.notes.push(format!("[travel] picked on the PC map: {to:03x}, no map screen\n"));
                            c.hold = false;
                            g.write_u8(this + RNO1, 2);
                            g.write_u8(this + RNO2, 0);
                            return;
                        }
                        c.notes.push(format!("[travel] {to:03x} is not on this map: showing it\n"));
                    }
                    if sel0 >= 0 || num == 0 {
                        // A story trip: the place picked for the player.
                        let def = g.read_u8(this + SEL1) as i8;
                        let to = if (0..num as i16).contains(&i16::from(def)) { def as u16 } else { 0 };
                        g.write_u16(this + CUR, to);
                        c.notes.push(format!("[travel] story trip to {:03x}: no map\n", g.read_u16(list + u32::from(to) * AREA_ROW)));
                        c.hold = false;
                        g.write_u8(this + RNO1, 2);
                        g.write_u8(this + RNO2, 0);
                        return;
                    }
                    let places = places(g, list, num);
                    let cursor = (g.read_u16(this + CUR) as usize).min(num - 1);
                    let names: Vec<String> = places.iter().map(|p| format!("{:03x} {}", p.area, p.name)).collect();
                    c.notes.push(format!("[travel] menu: {} (cursor {cursor})\n", names.join(", ")));
                    c.open = Some(Request { places, cursor });
                    c.answer = None;
                    c.hold = true;
                    g.write_u8(this + RNO2, 2);
                    return;
                }
                if rno2 != 2 {
                    return;
                }
                let Some(ans) = c.answer.take() else { return };
                let num = g.read_u16(this + NUM) as usize;
                let req = c.open.take();
                let pick = match ans {
                    Answer::Go(i) => Some(i),
                    Answer::Stay => req.as_ref().and_then(Request::stay),
                }
                .filter(|&i| i < num)
                .unwrap_or_else(|| g.read_u16(this + CUR) as usize);
                g.write_u16(this + CUR, pick as u16);
                let list = g.read_u32(this + P_AREA);
                let area = g.read_u16(list + pick as u32 * AREA_ROW);
                c.notes.push(format!("[travel] {ans:?}: to {area:03x}\n"));
                // The map's "chosen" sound, then its hand-over step.
                g.call(SE_CALL, &[SE_CHOSEN, u64::from(this), 0, 0, 0, 0], &[]);
                c.hold = false;
                g.write_u8(this + RNO1, 2);
                g.write_u8(this + RNO2, 0);
            }
            _ => {}
        }
    }

    fn after(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
        if call.addr != TASK_INIT || mode() != Mode::Menu {
            return;
        }
        // Hold the area's last picture from the start for a free choice,
        // so the map's fade-in never shows.
        let g = cx.guest();
        let scen = g.read_u16(SCENARIO);
        let free = set_for(g, scen).is_some_and(|(_, s0, _)| s0 < 0);
        if let Ok(mut c) = self.ctl.lock() {
            c.hold = free;
            c.open = None;
            c.answer = None;
        }
    }
}

/// The game is playing an area with no fade over it: the picture is one
/// the menu can be shown over (`classGAME_TASK` steps 1,1 at 0x4c45b0;
/// `classFADE_TASK` 0x503b40 attr bits 0 running / 2 fading out clear).
pub fn clean_picture(m: &crate::Machine) -> bool {
    let ram = &m.ram.main;
    let attr = ram[0x503b48];
    ram[0x4c45b0] == 1 && ram[0x4c45b1] == 1 && attr & 5 == 0
}

/// `classAREA` flags word 1 (0x4ea16c): 0x40000000 an event is running,
/// 0x1000000 a door jump is asked for, 0x800 the area is being left.
const AREA_FLAGS: u32 = 0x004e_a16c;
const BUSY: u32 = 0x4000_0000 | 0x0100_0000 | 0x800;
/// `classAREA` own step (0 = playing) and the exit mode pair / next area.
const AREA_STEP: u32 = 0x004e_a0d0 + 0x35;
const EXIT_MODE: u32 = 0x004b_e2f8;
const NEXT_AREA: u32 = 0x004b_e2ea;
/// `classGAME_TASK` step (1 = in an area).
const GAME_RNO: u32 = 0x004c_45b0;

/// The travel map the player can open where they stand: in a hub area
/// (one the map itself offers at this point of the story, as a free
/// choice), outdoors, while playing with nothing else going on (no
/// event, scene change, pause or fade). `None` anywhere else: indoors
/// (rooms are other areas), in missions and fights, in story trips.
pub fn here(m: &mut crate::Machine) -> Option<Request> {
    if !clean_picture(m) {
        return None;
    }
    let mut g = crate::debug::RamGuest(&mut m.ram);
    let g: &mut dyn Guest = &mut g;
    let area = g.read_u16(AREA_NO);
    if area >= 0x200
        || g.read_u8(AREA_STEP) != 0
        || g.read_u32(AREA_FLAGS) & BUSY != 0
        || g.read_u32(AREA_FLAGS2) & 0x80_0000 != 0
    {
        return None;
    }
    let scen = g.read_u16(SCENARIO);
    let (list, sel0, _) = set_for(g, scen)?;
    if sel0 >= 0 {
        return None;
    }
    let num = list_len(g, list);
    let places = places(g, list, num as usize);
    let cursor = places.iter().position(|p| p.here)?;
    Some(Request { places, cursor })
}

/// The game has just asked for its map (an exit event set exit mode 5/0
/// and the leave flag) and has not left the area yet: the places it will
/// offer, so the host can show the map at once instead of after the
/// game's fade out. `None` for a story trip, in [`Mode::Original`], or
/// when a trip is already picked.
pub fn exit_to_map(m: &mut crate::Machine, ctl: &Handle) -> Option<Request> {
    if mode() != Mode::Menu || ctl.lock().ok()?.pending.is_some() {
        return None;
    }
    let mut g = crate::debug::RamGuest(&mut m.ram);
    let g: &mut dyn Guest = &mut g;
    if g.read_u8(EXIT_MODE) != 5
        || g.read_u8(EXIT_MODE + 1) != 0
        || g.read_u16(NEXT_AREA) != 0xffff
        || g.read_u32(AREA_FLAGS) & 0x800 == 0
        || g.read_u8(GAME_RNO) != 1
    {
        return None;
    }
    let scen = g.read_u16(SCENARIO);
    let (list, sel0, _) = set_for(g, scen)?;
    if sel0 >= 0 {
        return None;
    }
    let num = list_len(g, list);
    let places = places(g, list, num as usize);
    let cursor = places.iter().position(|p| p.here).unwrap_or(0);
    Some(Request { places, cursor })
}

fn list_len(g: &mut dyn Guest, list: u32) -> u32 {
    let mut num = 0;
    while num < 32 && g.read_u16(list + num * AREA_ROW) != 4095 {
        num += 1;
    }
    num
}

/// Picks the place for a map the game asked for but the host already
/// answered ([`exit_to_map`]): the task takes it at once, as after [`go`],
/// without leaving again (the game is already on its way).
pub fn pick(ctl: &Handle, area: u16) {
    if let Ok(mut c) = ctl.lock() {
        c.pending = Some(area);
        c.notes.push(format!("[travel] map answered early: {area:03x}\n"));
    }
}

/// Leaves for `area` (one of [`here`]'s places) the way the game leaves
/// for its map (`classEVENT::event_exit`, exit mode 5/0); the jump map
/// task then picks `area` at once and never shows.
pub fn go(m: &mut crate::Machine, ctl: &Handle, area: u16) {
    if let Ok(mut c) = ctl.lock() {
        c.pending = Some(area);
        c.notes.push(format!("[travel] leaving for {area:03x}\n"));
    }
    m.ram.wr(EXIT_MODE, 5);
    m.ram.wr(EXIT_MODE + 1, 0);
    m.ram.wr(NEXT_AREA, 0xff);
    m.ram.wr(NEXT_AREA + 1, 0xff);
    let b = m.ram.rd(AREA_FLAGS + 1);
    m.ram.wr(AREA_FLAGS + 1, b | 0x08);
}

/// Adds the hook. It does nothing while [`mode`] is [`Mode::Original`].
pub fn install(m: &mut crate::Machine) -> Handle {
    let ctl: Handle = Arc::new(Mutex::new(Ctl::default()));
    m.hooks.get_or_insert_with(|| Box::new(crate::hooks::Hooks::new())).add(Box::new(Hook { ctl: Arc::clone(&ctl) }));
    ctl
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modes_parse() {
        assert_eq!(Mode::parse("menu"), Some(Mode::Menu));
        assert_eq!(Mode::parse("Original"), Some(Mode::Original));
        assert_eq!(Mode::parse("x"), None);
    }

    #[test]
    fn names_by_number() {
        assert_eq!(place_name(0), "The Forum");
        assert_eq!(place_name(4), "Temple");
        assert_eq!(place_name(12), "Pansa's House");
        assert_eq!(place_name(7), "Circus Maximus");
        assert_eq!(place_name(6), "Place 6");
        assert_eq!(place_name(99), "Place 99");
    }
}
