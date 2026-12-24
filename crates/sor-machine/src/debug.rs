//! Debug tools on the game side: start at any area and section, warp,
//! the game's place in the story, and cheats.
//!
//! Nothing here runs unless the host asks for it. [`install`] adds one call
//! hook; until the host arms a start or turns a cheat on, that hook only
//! looks at the call and changes nothing, so a run with it installed and
//! unused is the same run as one without. Everything the host shows
//! ([`GameInfo`], [`catalog`]) is read straight from RAM between frames,
//! not through the guest, so it does not count as game reads either.
//!
//! # How the game picks where to play
//!
//! The game's world is cut into *areas* (`area000.cpp`..`area119.cpp` in
//! the original source; the number is hex). `area >> 4` is the *stage*: the
//! group of areas that share one resource file (`stage_file`, 0x4275d0), so
//! moving between stages reloads data. Each area keeps its own progress
//! counter, its *scene number*, in the save data (`classSAVEDATA`
//! `get_scene_no`/`set_scene_no`); `scene_info_tbl` (0x460bd0) splits an
//! area's scene numbers into *sections* that set the enemies, objects,
//! weapons and music (for example the Colosseum's warm-up, its fights,
//! its finale). The story is told as 48 *chapters* (the save screen's place
//! names, messages 336..), and the arena fights are `STAGE_TBL` rows
//! (0x4af044) picked by `Area_kind`.
//!
//! A new game starts from the title's start table (`classTITLE_TASK::
//! start_info_set`, 0x13d3c0, rows at 0x428270): area, door, area kind and
//! type, player and weapons. A debug start puts the chosen row in the
//! table for that one call and puts the original back after it, so the
//! game's own new-game path does the rest; the chosen section's scene
//! number is written into the save data just before the game task loads
//! the area (`classGAME_TASK::task_init`, 0x143dd0). An in-game warp is the
//! game's own door jump: `classAREA::area_jump_req_set(Area, 1, area,
//! door, scene)` (0x1e6c20) with the request written straight into `Area`.
//!
//! The original has no stage-select menu left in this build (the title's
//! table only holds the story start and the extras' minigames), and the
//! screen-effect code still has its debug views (`debug_show_zbuffer`,
//! `debug_show_alpha`, `debug_show_objectid`... in `c_screfc.cpp`) but
//! nothing calls them.

use std::sync::{Arc, Mutex};

use sor_platform::mem::GuestMem;
use sor_ps2::Ps2F32;
use sor_sim::guest::Guest;

use crate::hooks::{Call, CallHook, HookCx};
use crate::mem::Ram;
use crate::Machine;

/// `classGLOBAL Global`.
pub const GLOBAL: u32 = 0x004b_e200;
/// `classAREA Area`.
pub const AREA: u32 = 0x004e_a0d0;
/// `classSAVEDATA` (the live save image).
pub const SAVEDATA: u32 = 0x0055_1c00;
/// `classMESSAGE` (the loaded message lists).
pub const MESSAGE: u32 = 0x004f_0830;

const START_INFO_SET: u32 = 0x0013_d3c0;
const GAME_TASK_INIT: u32 = 0x0014_3dd0;
const SET_SCENE_NO: u32 = 0x002f_24d0;
/// `classGAME_TASK::game_clear_check`: runs every frame of play.
const GAME_CLEAR_CHECK: u32 = 0x0014_0c10;
/// `classSAVEDATA::pl_change(id, kind)`: the story's own change of character.
const PL_CHANGE: u32 = 0x002f_2190;
/// `classSAVEDATA::mPl_id`.
const PL_ID: u32 = SAVEDATA + 0xa68;
const PL_LIFE_SET: u32 = 0x0015_9420;
const COM_DAMAGE_LIFE_SET: u32 = 0x001b_8bc0;

const AREA_INFO_TBL: u32 = 0x0046_48f0;
const SCENE_INFO_TBL: u32 = 0x0046_0bd0;
const SCENE_INFO_END: u32 = 0x0046_4880;
const STAGE_TBL: u32 = 0x004a_f044;
const STAGE_ROWS: u32 = 39;

/// Chapter place names (message list 8, English copy 9), as the save
/// screen shows them; `Global.Save_name_id` indexes this.
pub const CHAPTER_MSG: [u16; 48] = [
    336, 337, 338, 339, 340, 341, 342, 343, 344, 345, 346, 347, 352, 349, 350, 351, 348, 353, 354, 355, 356, 357, 358, 359,
    360, 361, 362, 363, 364, 365, 366, 367, 368, 369, 370, 371, 372, 373, 374, 375, 379, 380, 381, 382, 383, 412, 413, 414,
];
const CFG_MESS_TYPE: u32 = 0x0055_140f;

/// Where a debug start or warp goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Place {
    pub area: u16,
    pub door: u8,
    /// Scene number for the area's progress (`None`: the save's own).
    pub scene: Option<i16>,
    /// `Global.Area_kind` / `Area_type` (arena fights: the `STAGE_TBL`
    /// row and its kind). `None` keeps the start table's.
    pub kind: Option<u8>,
    pub area_type: Option<u8>,
    /// Player character id (`PL_CMN_DATA::mode`); `None` keeps the start
    /// table's (the story's), or for a warp the one being played, unless
    /// the area needs the other one (see [`warp`]).
    pub player: Option<u16>,
}

/// What the host asks of the hook. Shared with the host by [`Handle`].
#[derive(Debug, Default)]
pub struct Ctl {
    /// The next new game starts here (consumed when it does).
    pub start: Option<Place>,
    /// Scene to write for `start` once the game task loads the area.
    scene_due: Option<(u16, i16)>,
    /// The player takes no damage.
    pub god: bool,
    /// Every hit on an enemy kills it.
    pub one_hit: bool,
    /// `start_info_set` ran with the start armed.
    armed_seen: bool,
    /// Original start-table row while a start is in progress.
    saved_row: Option<(u32, [u8; 14])>,
    /// Log lines for the host.
    pub notes: Vec<String>,
}

impl Ctl {
    /// No start is armed or in progress (everything the hook keeps for a
    /// new game is done with): the game's future no longer depends on it.
    pub fn settled(&self) -> bool {
        self.start.is_none() && self.scene_due.is_none() && !self.armed_seen && self.saved_row.is_none()
    }
}

pub type Handle = Arc<Mutex<Ctl>>;

struct DebugHook {
    ctl: Handle,
}

impl CallHook for DebugHook {
    fn name(&self) -> &str {
        "debug tools"
    }

    fn addrs(&self) -> Vec<u32> {
        vec![START_INFO_SET, GAME_TASK_INIT, PL_LIFE_SET, COM_DAMAGE_LIFE_SET]
    }

    fn before(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
        let Ok(mut c) = self.ctl.lock() else { return };
        let arg = |i: usize| call.int.get(i).copied().unwrap_or(0);
        match call.addr {
            START_INFO_SET => {
                // The title calls this more than once (its own setup, then
                // New Game), so the start stays armed until the game task
                // loads the area.
                let Some(p) = c.start else { return };
                let row = arg(1) as u32;
                let g = cx.guest();
                let mut old = [0u8; 14];
                for (i, b) in old.iter_mut().enumerate() {
                    *b = g.read_u8(row + i as u32);
                }
                let mut new = old;
                new[0..2].copy_from_slice(&p.area.to_le_bytes());
                new[2] = p.door;
                if let Some(k) = p.kind {
                    new[3] = k;
                }
                if let Some(t) = p.area_type {
                    new[4] = t;
                }
                if let Some(pl) = p.player.or_else(|| player_for(p.area, old[6]).map(u16::from)) {
                    new[6..8].copy_from_slice(&pl.to_le_bytes());
                }
                for (i, b) in new.iter().enumerate() {
                    g.write_u8(row + i as u32, *b);
                }
                c.saved_row = Some((row, old));
                c.scene_due = p.scene.map(|s| (p.area, s));
                c.armed_seen = true;
                c.notes.push(format!(
                    "[debug] new game starts at area {:03x} door {}{}\n",
                    p.area,
                    p.door,
                    p.scene.map(|s| format!(" scene {s}")).unwrap_or_default()
                ));
            }
            GAME_TASK_INIT => {
                if !std::mem::take(&mut c.armed_seen) {
                    return;
                }
                let Some(p) = c.start.take() else { return };
                let g = cx.guest();
                // Only when the game really starts where asked.
                if g.read_u16(GLOBAL + 0xe8) != p.area {
                    c.start = Some(p);
                    return;
                }
                c.notes.push(format!("[debug] started at area {:03x}\n", p.area));
                let Some((area, scene)) = c.scene_due.take() else { return };
                let g = cx.guest();
                g.call(SET_SCENE_NO, &[u64::from(SAVEDATA), u64::from(area), scene as u16 as u64], &[]);
            }
            PL_LIFE_SET if c.god => {
                // (this, life change, flag): no losses.
                let life = arg(1) as i32;
                if life < 0 && call.int.len() > 1 {
                    call.int[1] = 0;
                }
            }
            COM_DAMAGE_LIFE_SET if c.one_hit => {
                // (this, damage): enemies only (mChr_type +1 is 0 for the
                // player, whose damage goes through Pl_life_set).
                let this = arg(0) as u32;
                let dmg = arg(1) as i32;
                if dmg > 0 && call.int.len() > 1 && cx.guest().read_u8(this.wrapping_add(1)) != 0 {
                    call.int[1] = 30000;
                }
            }
            _ => {}
        }
    }

    fn after(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
        if call.addr != START_INFO_SET {
            return;
        }
        let Ok(mut c) = self.ctl.lock() else { return };
        if let Some((row, old)) = c.saved_row.take() {
            let g = cx.guest();
            for (i, b) in old.iter().enumerate() {
                g.write_u8(row + i as u32, *b);
            }
        }
    }
}

/// Adds the debug hook to the machine and returns its controls.
pub fn install(m: &mut Machine) -> Handle {
    let ctl: Handle = Arc::default();
    m.hooks
        .get_or_insert_with(|| Box::new(crate::hooks::Hooks::new()))
        .add(Box::new(DebugHook { ctl: Arc::clone(&ctl) }));
    ctl
}

/// Asks the running game for a door jump to `p` (the game's own area
/// change, as a door or event would make it). Only does something while
/// an area is being played; returns whether the request was placed.
/// Changes the character first when `p` names one, or when the one being
/// played would leave people in the area without their motion data.
pub fn warp(m: &mut Machine, p: Place) -> bool {
    let r = &mut m.ram;
    if r.read_u8(AREA + 0x65) != 0 || !in_game(r) {
        return false;
    }
    let now = r.read_u8(PL_ID);
    let player = match p.player {
        Some(n) => Some(n as u8).filter(|n| *n != now),
        None => player_for(p.area, now),
    };
    let Some(id) = player else {
        area_request(&mut RamGuest(&mut m.ram), p);
        return true;
    };
    if m.warp_player.is_none() {
        let due = WarpPlayer::default();
        m.hooks.get_or_insert_with(|| Box::new(crate::hooks::Hooks::new())).add(Box::new(WarpPlayerHook(Arc::clone(&due))));
        m.warp_player = Some(due);
    }
    if let Some(Ok(mut due)) = m.warp_player.as_ref().map(|d| d.lock()) {
        *due = Some((p, id));
    }
    true
}

/// Writes the door jump to `p` into `classAREA`: +0x65 request, +0x66
/// door, +0x67 scene, +0x68 area.
fn area_request(g: &mut dyn Guest, p: Place) {
    g.write_u8(AREA + 0x66, p.door);
    g.write_u8(AREA + 0x67, p.scene.map_or(0xff, |s| s.clamp(0, 0xfe) as u8));
    g.write_u16(AREA + 0x68, p.area);
    g.write_u8(AREA + 0x65, 1);
}

/// Areas with people who move with Agrippa's motion data. That data comes
/// with his own files, so with Octavianus there these people have none:
/// they stand in the model's rest pose, arms out and sunk to the waist.
/// The story never brings Octavianus here. Found by loading every area
/// with each character (the `pose-check` tool).
static AGRIPPA_AREAS: &[u16] = &[
    0x010, 0x011, 0x012, 0x013, 0x054, 0x056, 0x063, 0x070, 0x071, 0x072, 0x074, 0x078, 0x079, 0x080, 0x082, 0x085, 0x087, 0x08a, 0x08d,
    0x0c0, 0x0c5, 0x0c7, 0x0f1, 0x0f2, 0x101, 0x102, 0x104, 0x106, 0x108, 0x109, 0x111, 0x112, 0x115, 0x116, 0x118, 0x119,
];
/// The same the other way round.
static OCTAVIANUS_AREAS: &[u16] = &[0x020, 0x0a0, 0x0ac];

/// The character to change to so that everyone in `area` has their motion
/// data; `None` when `now` (a player id) will do.
fn player_for(area: u16, now: u8) -> Option<u8> {
    let octavianus = now >> 4 == 1;
    if octavianus && AGRIPPA_AREAS.contains(&area) {
        // pl_change picks the outfit that fits the story's progress.
        Some(0x00)
    } else if !octavianus && OCTAVIANUS_AREAS.contains(&area) {
        Some(0x10)
    } else {
        None
    }
}

/// A [`warp`] that changes the character first, and the character.
pub type WarpPlayer = Arc<Mutex<Option<(Place, u8)>>>;

/// Changes the character for a warp, from inside the game's own frame
/// (`pl_change` is game code and needs the running guest), then places the
/// warp: `pl_change` loads where that character was last, over any area
/// asked for before it.
struct WarpPlayerHook(WarpPlayer);

impl CallHook for WarpPlayerHook {
    fn name(&self) -> &str {
        "debug warp player"
    }

    fn addrs(&self) -> Vec<u32> {
        vec![GAME_CLEAR_CHECK]
    }

    fn before(&mut self, cx: &mut HookCx<'_>, _call: &mut Call) {
        let Some((p, id)) = self.0.lock().ok().and_then(|mut d| d.take()) else { return };
        let g = cx.guest();
        g.call(PL_CHANGE, &[u64::from(SAVEDATA), u64::from(id), 0], &[]);
        area_request(g, p);
    }
}

/// Whether an area is loaded and running (not the title or a menu task).
fn in_game(r: &mut Ram) -> bool {
    // classAREA::m35 is the area's own step; the area number is in range.
    let area = r.read_u16(GLOBAL + 0xe8);
    area < 0x200 && r.read_u8(AREA + 0x35) == 0
}

/// The game's place in the story, for the debug overlay.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GameInfo {
    pub area: u16,
    pub door: u8,
    pub scene: i16,
    pub next_area: u16,
    pub area_kind: u8,
    pub area_type: u8,
    pub mission: i8,
    pub story: i8,
    pub fight: i8,
    pub chapter: u8,
    pub difficulty: u8,
    pub game_id: u8,
    pub game_time: i32,
    /// The chapter's place name, when its message list is loaded.
    pub chapter_name: Option<String>,
}

pub fn info(m: &mut Machine) -> GameInfo {
    let r = &mut m.ram;
    let g = GLOBAL;
    let chapter = r.read_u8(g + 0x10b);
    let mut i = GameInfo {
        area: r.read_u16(g + 0xe8),
        door: r.read_u8(g + 0xf4),
        scene: r.read_u16(g + 0xe0) as i16,
        next_area: r.read_u16(g + 0xea),
        area_kind: r.read_u8(g + 0xfe),
        area_type: r.read_u8(g + 0xfd),
        mission: r.read_u8(g + 0xff) as i8,
        story: r.read_u8(g + 0x100) as i8,
        fight: r.read_u8(g + 0x102) as i8,
        chapter,
        difficulty: r.read_u8(g + 0x104),
        game_id: r.read_u8(g + 0x118),
        game_time: r.read_u32(g + 0x114) as i32,
        chapter_name: None,
    };
    i.chapter_name = chapter_name(m, chapter);
    i
}

/// A chapter's place name from the loaded message lists, if they are.
pub fn chapter_name(m: &mut Machine, chapter: u8) -> Option<String> {
    let no = *CHAPTER_MSG.get(usize::from(chapter))?;
    let mut g = RamGuest(&mut m.ram);
    let english = g.read_u8(CFG_MESS_TYPE) != 0;
    let lists: [u32; 2] = if english { [9, 8] } else { [8, 9] };
    lists.iter().find_map(|&l| crate::pctext::message_text(&mut g, MESSAGE, l, u32::from(no)))
}

/// One section of an area: a range of its scene numbers with its own set
/// of enemies, objects and music.
#[derive(Debug, Clone, PartialEq)]
pub struct Section {
    /// First scene number of the range (the one a start uses).
    pub scene: i16,
    /// Last one (`None`: open-ended).
    pub last: Option<i16>,
    pub em_set: i8,
    pub om_set: i8,
    pub wp_set: i8,
    pub bgm: i8,
}

/// An area the game knows, with its sections.
#[derive(Debug, Clone, PartialEq)]
pub struct AreaEntry {
    pub area: u16,
    pub sections: Vec<Section>,
}

impl AreaEntry {
    pub fn stage(&self) -> u16 {
        self.area >> 4
    }
}

/// An arena fight (`STAGE_TBL` row = `Area_kind`).
#[derive(Debug, Clone, PartialEq)]
pub struct Fight {
    pub kind: u8,
    /// The chapter it belongs to (`Save_name_id`).
    pub chapter: u8,
    pub raw: [u16; 5],
}

/// Every area in the game's area table with its sections, read from the
/// game's own tables in RAM (so no game data lives in this source).
pub fn catalog(m: &mut Machine) -> (Vec<AreaEntry>, Vec<Fight>) {
    let r = &mut m.ram;
    let mut areas: Vec<AreaEntry> = Vec::new();
    for i in 0..256u32 {
        let no = r.read_u32(AREA_INFO_TBL + i * 12) as i32;
        if !(0..0x200).contains(&no) {
            break;
        }
        areas.push(AreaEntry { area: no as u16, sections: Vec::new() });
    }
    let mut a = SCENE_INFO_TBL;
    while a + 18 <= SCENE_INFO_END {
        let area = r.read_u16(a) as i16;
        let min = r.read_u16(a + 2) as i16;
        let max = r.read_u16(a + 4) as i16;
        let s = Section {
            scene: min.max(0),
            last: (max >= 0).then_some(max),
            wp_set: r.read_u8(a + 7) as i8,
            om_set: r.read_u8(a + 8) as i8,
            em_set: r.read_u8(a + 9) as i8,
            bgm: r.read_u8(a + 12) as i8,
        };
        a += 18;
        if area < 0 {
            continue;
        }
        match areas.iter_mut().find(|e| e.area == area as u16) {
            Some(e) => {
                if !e.sections.iter().any(|x| x.scene == s.scene) {
                    e.sections.push(s);
                }
            }
            None => areas.push(AreaEntry { area: area as u16, sections: vec![s] }),
        }
    }
    areas.sort_by_key(|e| e.area);
    for e in &mut areas {
        e.sections.sort_by_key(|s| s.scene);
        if e.sections.is_empty() {
            e.sections.push(Section { scene: 0, last: None, em_set: -1, om_set: -1, wp_set: -1, bgm: -1 });
        }
    }
    let fights = (0..STAGE_ROWS)
        .map(|k| {
            let mut raw = [0u16; 5];
            for (j, v) in raw.iter_mut().enumerate() {
                *v = r.read_u16(STAGE_TBL + k * 10 + j as u32 * 2);
            }
            Fight { kind: k as u8, chapter: raw[1] as u8, raw }
        })
        .collect();
    (areas, fights)
}

/// Guest view of RAM alone, for code that only reads and writes memory
/// (message text). Game calls are not possible through it.
pub(crate) struct RamGuest<'a>(pub(crate) &'a mut Ram);

impl Guest for RamGuest<'_> {
    fn read_u8(&mut self, a: u32) -> u8 {
        GuestMem::read_u8(self.0, a)
    }
    fn read_u16(&mut self, a: u32) -> u16 {
        GuestMem::read_u16(self.0, a)
    }
    fn read_u32(&mut self, a: u32) -> u32 {
        GuestMem::read_u32(self.0, a)
    }
    fn read_u64(&mut self, a: u32) -> u64 {
        GuestMem::read_u64(self.0, a)
    }
    fn read_u128(&mut self, a: u32) -> u128 {
        u128::from(GuestMem::read_u64(self.0, a)) | (u128::from(GuestMem::read_u64(self.0, a + 8)) << 64)
    }
    fn write_u8(&mut self, a: u32, v: u8) {
        GuestMem::write_u8(self.0, a, v)
    }
    fn write_u16(&mut self, a: u32, v: u16) {
        GuestMem::write_bytes(self.0, a, &v.to_le_bytes())
    }
    fn write_u32(&mut self, a: u32, v: u32) {
        GuestMem::write_bytes(self.0, a, &v.to_le_bytes())
    }
    fn write_u64(&mut self, a: u32, v: u64) {
        GuestMem::write_bytes(self.0, a, &v.to_le_bytes())
    }
    fn write_u128(&mut self, a: u32, v: u128) {
        GuestMem::write_bytes(self.0, a, &v.to_le_bytes())
    }
    fn call(&mut self, _addr: u32, _int: &[u64], _float: &[Ps2F32]) -> (u64, Ps2F32) {
        (0, Ps2F32::ZERO)
    }
}

/// Every loaded message as (list, number, text): for tools that look up
/// what a scene says (e.g. the Octavianus recap texts).
pub fn loaded_messages(m: &mut Machine) -> Vec<(u32, u32, String)> {
    let mut g = RamGuest(&mut m.ram);
    let mut out = Vec::new();
    for l in 0..16u32 {
        for no in 0..4096u32 {
            match crate::pctext::message_text(&mut g, MESSAGE, l, no) {
                Some(s) => out.push((l, no, s)),
                None if g.read_u32(MESSAGE + 0) == u32::MAX => break,
                None => {}
            }
        }
    }
    out
}

/// One loaded message's text (list, number), if loaded.
pub fn message(m: &mut Machine, list: u32, no: u32) -> Option<String> {
    let mut g = RamGuest(&mut m.ram);
    crate::pctext::message_text(&mut g, MESSAGE, list, no)
}

/// Puts player 1 next to a standing gladiator (one of `foes`, if given),
/// facing them, on another side of them each `turn` (one may be a wall).
pub fn hunt(m: &mut crate::Machine, foes: Option<&[u32]>, turn: u64) {
    let (dx, dz, dir) = [(50.0, 0.0, -1024i16), (0.0, 50.0, 2048), (-50.0, 0.0, 1024), (0.0, -50.0, 0)][(turn % 4) as usize];
    let rd = |m: &mut crate::Machine, a: u32| (0..4).fold(0u32, |v, i| v | (m.ram.rd(a + i) as u32) << (8 * i));
    let p1 = rd(m, crate::coop::PLAYER_SLOTS);
    let target = crate::enemies::works_in(m, crate::enemies::NPC_LIST)
        .into_iter()
        .chain(crate::enemies::works_in(m, crate::enemies::EM_LIST))
        .find(|w| w.4 > 0 && w.2 & 8 == 0 && foes.is_none_or(|l| l.contains(&w.0)));
    if let (true, Some(t)) = (p1 != 0, target) {
        for base in [0x90u32, 0xa0, 0x390] {
            for i in 0..12u32 {
                let b = m.ram.rd(t.0 + 0x90 + i);
                m.ram.wr(p1 + base + i, b);
            }
            for (o, d) in [(0u32, dx), (8, dz)] {
                let v: f32 = f32::from_bits(rd(m, p1 + base + o)) + d;
                for (i, b) in v.to_bits().to_le_bytes().into_iter().enumerate() {
                    m.ram.wr(p1 + base + o + i as u32, b);
                }
            }
        }
        for (i, b) in dir.to_le_bytes().into_iter().enumerate() {
            m.ram.wr(p1 + 0xb2 + i as u32, b);
        }
    }
}

#[cfg(test)]
mod warp_player_tests {
    use super::player_for;

    #[test]
    fn a_warp_brings_the_character_the_area_needs() {
        // Octavianus to the gladiators' hall (the man sunk in the floor).
        assert_eq!(player_for(0x011, 0x10), Some(0x00));
        assert_eq!(player_for(0x011, 0x13), Some(0x00));
        // Agrippa in any outfit stays as he is there.
        assert_eq!(player_for(0x011, 0x00), None);
        assert_eq!(player_for(0x011, 0x02), None);
        assert_eq!(player_for(0x0a0, 0x01), Some(0x10));
        assert_eq!(player_for(0x0a0, 0x10), None);
        // Everywhere else nobody is changed.
        assert_eq!(player_for(0x041, 0x10), None);
        assert_eq!(player_for(0x041, 0x01), None);
    }
}
