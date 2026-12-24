//! Game logic at any frame rate: where the game is between two of its own
//! 60 fps steps, worked out by the game's own code.
//!
//! The game counts in whole 60ths of a second everywhere (timers, combo
//! windows, "animation frame == 30"), so its state only ever changes in
//! whole steps, exactly as the original does. For a picture at the time
//! `n + a` (0 < a <= 1) after step `n`, a *trial* runs the parts of the
//! step that move, from the state after step `n`, with the input as it is
//! now. Its result is where they are heading; the picture shows the share
//! `a` of the way there. Every write the trial made is then undone, and
//! when `n + 1` comes the real step runs from the same state.
//!
//! So a timer cannot run fast or slow at another frame rate, and a press
//! or a turn of the stick shows in the very next picture.
//!
//! During a trial (see [`Ctx::call_trial`]):
//! - each write to main memory is logged with what was there
//!   ([`crate::mem::Undo`]), and put back newest first;
//! - system calls (kernel, sound, disc, DMA) are not made: they answer 0,
//!   but for reading the pad, and are counted by address;
//! - only hooks that say so run ([`crate::hooks::CallHook::trial`]), and
//!   the drawing capture is out of the machine;
//! - `classMODEL::draw_entry` draws nothing: it notes the model's joints.

use std::collections::BTreeMap;
use std::panic::{self, AssertUnwindSafe};
use std::sync::Arc;

use sor_native::items::Mat4;
use sor_platform::pad::PadInput;
use sor_ps2::Ps2F32;
use sor_sim::guest::Guest;

use crate::coop::{POS, POS_OLD};
use crate::live_pose::{self, ModelPose};
use crate::{Boot, Ctx, RunState};

/// `classMODEL::draw_entry(this, tag)`.
pub(crate) const DRAW_ENTRY: u32 = 0x0015_26f0;
/// `classGAME_TASK::task_move_main(this)`: one step of play.
pub(crate) const TASK_MOVE_MAIN: u32 = 0x0014_2180;
const PAD_MAIN: u32 = 0x0012_dd40;
const PAD: u32 = 0x004b_c400;
const WBUF_SWAP: u32 = 0x001e_92d0;
const SYSTEM: u32 = 0x004e_a140;
const WORK_MAN: u32 = 0x004e_69e0;
const ENEMY_MAN: u64 = 0x4e7ce0;
/// `CONFIGDATA`'s video mode.
const VIDEO_MODE: u32 = 0x0055_1402;
/// Its top bit stops the game's clock.
const FLAGS_STOP: u32 = 0x004e_a198;
/// `classSYSTEM::mDisplay_list`.
const DISPLAY_LIST: u32 = 0x23b0;
const DISPLAY_LIST_CLEAR: u32 = 0x0021_ec60;
const SCENE_SWAP: u32 = 0x0014_d740;
/// `classCOCKPIT::check_round_items`: what the action button does here
/// (leap, climb, open, pick up). It sets the player going, so without it
/// all of these would start a step late in a trial.
const ROUND_ITEMS: u32 = 0x0020_9c30;
const COCKPIT: u64 = 0x4f_f610;
/// `classSNDSYS`, and its count of sounds asked for and not started yet.
const SOUND: u32 = 0x0050_4cc0;
const SOUND_REQUESTS: u32 = 0x3171;
/// `classSNDDRV::Vch_status` (0x40 bytes a channel): steps until the channel
/// takes the next sound.
const SOUND_WAIT: u32 = 0x23a0 + 0x25;
const SOUND_CHANNELS: u32 = 48;
/// Frame counters `main_loop` adds one to.
const FRAME_COUNTS: [u32; 2] = [0x0055_2658, 0x004b_e314];
const SCENE_WC: u32 = 0x004d_38b0;
const SCENE_WS: u32 = 0x004d_3930;
/// Loop turns a trial may take before it counts as stuck.
const BUDGET: u64 = 20_000_000;

/// How much of the step a trial runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    /// All of `task_move_main` (tests: the exact next step).
    Full,
    /// Everything that moves: once per 60th.
    Wide,
    /// What answers the player: the player, their weapons, the camera.
    Near,
}

/// One call of a trial: a game function and its integer arguments.
pub type Step = (u32, &'static [u64]);

/// `Scope::Wide`, in `task_move_main`'s order.
const WIDE: &[Step] = &[
    (0x0016_eb70, &[WORK_MAN as u64, -1i64 as u64]), // WORK_MAN::update
    (0x0014_5f10, &[0x4c_8a60, 1]),                  // ADJ_SCR_MAN::prepare
    (0x0014_5f10, &[0x4c_8ad0, 1]),
    (0x001d_3710, &[ENEMY_MAN]),       // ENEMY_MAN: this step's flags
    (ROUND_ITEMS, &[COCKPIT]),
    (0x0017_2f90, &[0x4b_1c08]),       // HIT_MAN::que_clear
    (CTRL_MOVE, &[WORK_MAN as u64, 0]), // ctrl_move
    (AREA_MAIN, &[0x4e_a0d0]),
    (0x0017_6a90, &[0x4e_7080]),       // LOCKON_MAN::que_clear
    (0x0032_8ba0, &[0x55_6c50]),       // AVOID_OBJ_MAN::prepare
    (0x0037_db60, &[0x55_f8e0]),       // new weapons for the arena
    (PLAYER_MOVE, &[WORK_MAN as u64]),
    (0x0016_e800, &[WORK_MAN as u64]), // player_after_move
    (CTRL_MOVE, &[WORK_MAN as u64, 2]),
    (0x0032_fb60, &[0x55_8540]),       // the enemies' shared searches
    (0x001d_40e0, &[ENEMY_MAN]),       // who may attack
    (0x0028_84f0, &[0x52_6aa0]),       // world units: enemies
    (0x0016_e730, &[WORK_MAN as u64]), // enemy_move
    (0x001d_40a0, &[ENEMY_MAN]),
    (0x0028_8330, &[0x52_6aa0]),       // world units: people
    (0x0016_e660, &[WORK_MAN as u64]), // npc_move
    (0x0016_e490, &[WORK_MAN as u64]), // om_move
    (WEAPON_MOVE, &[WORK_MAN as u64]), // weapon_move
    (0x0016_e7a0, &[WORK_MAN as u64]), // player_recalc
    (0x0016_e6d0, &[WORK_MAN as u64]), // enemy_recalc
    (0x0016_e600, &[WORK_MAN as u64]), // npc_recalc
    (CTRL_MOVE, &[WORK_MAN as u64, 1]),
    (crate::CAM_CTRL_MOVE, &[0x52_3230]),
];

/// `Scope::Near`.
const NEAR: &[Step] = &[
    (0x0014_5f10, &[0x4c_8a60, 1]),
    (0x0014_5f10, &[0x4c_8ad0, 1]),
    (ROUND_ITEMS, &[COCKPIT]),
    (AREA_MAIN, &[0x4e_a0d0]),
    (PLAYER_MOVE, &[WORK_MAN as u64]),
    (0x0016_e800, &[WORK_MAN as u64]),
    (HELD_WEAPONS, &[]),
    (PUSHES, &[]),
    (0x0016_e7a0, &[WORK_MAN as u64]),
    (crate::CAM_CTRL_MOVE, &[0x52_3230]),
];

/// In a list of steps, not a game function: `weapon_main` of the weapons
/// the players hold. The others go by their holders, whom `Near` does not
/// move.
const HELD_WEAPONS: u32 = 0;
/// The same: moves the players as the enemies, people and objects moved
/// them (pushed aside, held) in this step's wide trial. Without it the
/// camera, which follows the player's place, shakes.
const PUSHES: u32 = 4;
/// The camera's own fields, from [`crate::CAM_CTRL_MOVE`]'s `this`. Bosses
/// and objects set some while they move (a boss's framing, a lever's), so a
/// near trial takes over what they set in this step's wide one.
const CAM_FIELDS: std::ops::Range<u32> = 0x52_3230..0x52_3630;
/// The camera's flag word: bits, taken over one by one.
const CAM_FLAGS: u32 = 0x0052_33a4;
/// `classWORK_CORE::mAng`: an object in use (a lever) turns the player.
const FACING: u32 = 0xb0;
/// Two flag words of a player that someone pushing them sets:
/// `player_recalc` then puts the player out of the wall and on the ground
/// again, and clears the second one.
const PUSHED: [u32; 2] = [0x294, 0x298];
/// `classAREA::area_main`: the area's own script, which moves the camera in
/// openings. `task_move_main` leaves it out while bit 0x200000 of
/// [`AREA_WORD`] is set.
const AREA_MAIN: u32 = 0x001e_6d60;
const AREA_WORD: u32 = 0x004e_a170;
/// While bit 0x40000000 is set `task_move_main` runs an event's script and
/// none of [`WIDE`].
const EVENT_WORD: u32 = 0x004e_a16c;
/// `WORK_MAN::enemy_move` and `player_recalc`: pushes come between them.
const ENEMY_MOVE: u32 = 0x0016_e730;
/// `WORK_MAN::ctrl_move(this, group)`.
const CTRL_MOVE: u32 = 0x0016_e400;
/// `WORK_MAN::weapon_move`.
const WEAPON_MOVE: u32 = 0x0016_e510;
const PLAYER_RECALC: u32 = 0x0016_e7a0;
const WEAPON_MAIN: u32 = 0x001a_6f70;
const PLAYER_MOVE: u32 = 0x0016_e870;
/// The one random word every draw of the game turns.
const RANDOM: u32 = 0x004e_c270;
/// `classWEAPON::mpParent`.
const WEAPON_PARENT: u32 = 0x384;
/// `classCHARACTER::mpHold`: who this one holds or is held by.
const HOLD: u32 = 0x484;
/// `classWORK_CORE::mRno0`, `mRno1`: what a player is doing.
const RNO: u32 = 0x14;
/// `mRno1` of a player who holds nobody and is held by nobody (`mRno0` 1):
/// standing, walking, turning, running, stopping, attacking, on guard.
/// 0x29 is a grab.
const FREE: &[u8] = &[0x00, 0x01, 0x17, 0x19, 0x1c, 0x1d, 0x2b, 0x2f];
/// How far apart two people in a grab can be, in game units (a man is
/// about 170 tall).
const REACH: f32 = 300.0;
/// `Global.Area_type`: 1 = a chariot race.
const AREA_TYPE: u32 = 0x004b_e2fd;
/// `classWORK_CORE::mBe_flag`; 8 = to be removed.
const BE_FLAG: u32 = 0;

/// Where the models and the camera are.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Poses {
    /// Joints (`mpWnmat`, world) of each model drawn, by the model's
    /// address (`PartKey::instance`).
    pub models: BTreeMap<u32, Vec<Mat4>>,
    /// The same with what [`live_pose`] needs to blend them.
    pub rigs: live_pose::Poses,
    /// The camera's world-to-clip and world-to-screen matrices.
    pub wc: Mat4,
    pub ws: Mat4,
    /// The camera itself, and the mouse turning in a trial's input: what
    /// [`crate::live_camera::at`] takes.
    pub cam: Option<crate::live_camera::Cam>,
    pub turn: crate::live_camera::Turn,
    /// The effect list ([`crate::live_fx`]), when it is wanted and `Scope`
    /// has it (not [`Scope::Near`]).
    pub fx: Option<std::sync::Arc<sor_native::live_fx::Fx>>,
}

impl Poses {
    /// `models` as noted when each was drawn. Something moved later in the
    /// step may still place one (a chariot its rider), and the picture is
    /// made after the step: read them again as the step left them. One that
    /// was hidden since it was drawn still counts, as it is in the picture.
    fn new(mut models: BTreeMap<u32, ModelPose>, props: &[(u32, Mat4, Mat4)], g: &mut dyn Guest) -> Poses {
        for (&k, m) in &mut models {
            if let Some(now) = live_pose::model_kept(g, k).filter(|n| n.module == m.module && n.wmat == m.wmat) {
                *m = now;
            }
        }
        // A prop held in VR or thrown is moved after it is drawn. The
        // trial draws it where the step left it, moved on by the newest
        // hand: that is where it starts from.
        for (w, was, now) in props {
            let Some(p) = models.get_mut(&(w + PL_MODEL)) else { continue };
            let go = sor_native::interp::mul(&sor_native::interp::rigid_inverse(was), now);
            p.world = sor_native::interp::mul(&p.world, &go);
            for j in &mut p.joints {
                j.world = sor_native::interp::mul(&j.world, &go);
                j.drawn = sor_native::interp::mul(&j.drawn, &go);
            }
        }
        let mut rigs = live_pose::Poses::of(models);
        live_pose::owners(g, &mut rigs);
        Poses { models: rigs.drawn(), rigs, wc: mat4(g, SCENE_WC), ws: mat4(g, SCENE_WS), cam: None, turn: Default::default(), fx: None }
    }

    /// A wide trial's poses with a later near trial's in their place: the
    /// player, what they hold, and the camera.
    pub fn with_near(mut self, near: &Poses) -> Poses {
        self.models.extend(near.models.iter().map(|(k, v)| (*k, v.clone())));
        self.rigs.put(&near.rigs);
        (self.wc, self.ws, self.cam, self.turn) = (near.wc, near.ws, near.cam, near.turn);
        self
    }
}

/// What one trial did, for tuning and tests.
#[derive(Clone, Debug, Default)]
pub struct Stats {
    pub run_us: u64,
    pub undo_us: u64,
    /// Writes logged.
    pub writes: usize,
    /// System calls not made, by address, with how often.
    pub skipped: BTreeMap<u32, u32>,
    /// The game functions that drew each model, innermost first.
    pub who: BTreeMap<u32, [u32; 3]>,
}

/// A player's place before and after the others moved: (work, before,
/// after).
pub(crate) type Push = (u32, [f32; 3], [f32; 3]);
/// What a near trial takes from this step's wide one: words to write before
/// the camera moves; what the others set, (address, before, after); the
/// weapons of players whom something else moved; the random word at some
/// moves (see [`Notes`]).
#[derive(Clone, Default)]
pub(crate) struct Others {
    moved: Vec<(u32, u32)>,
    /// The players' [`PUSHED`] words: (address, before the enemies moved, at
    /// `player_recalc`).
    pushed: Vec<(u32, u32, u32)>,
    set: Vec<(u32, u32, u32)>,
    led: Vec<u32>,
    dice: BTreeMap<u32, u32>,
}

/// The running trial's notes (in the trial's [`Ctx`]).
#[derive(Default)]
pub(crate) struct Notes {
    pub models: BTreeMap<u32, ModelPose>,
    pub skipped: BTreeMap<u32, u32>,
    pub who: BTreeMap<u32, [u32; 3]>,
    /// The game's random word as each weapon's move found it, and the
    /// players' (key 0).
    pub dice: BTreeMap<u32, u32>,
    /// Who enters which effect record, when the effects are wanted.
    pub fx: Option<crate::live_fx::Noted>,
}

pub(crate) fn mat4(g: &mut dyn Guest, at: u32) -> Mat4 {
    let mut m = [[0.0f32; 4]; 4];
    for (r, row) in m.iter_mut().enumerate() {
        for (c, v) in row.iter_mut().enumerate() {
            *v = f32::from_bits(g.read_u32(at + r as u32 * 16 + c as u32 * 4));
        }
    }
    m
}

/// The joints model `this` is drawn with (an attached one, attribute
/// 0x2000, uses its parent's), or `None` when it is hidden.
pub(crate) fn joints(g: &mut dyn Guest, this: u32) -> Option<Vec<Mat4>> {
    // Not 0x100_0000, out of view: `draw_entry` itself decides that anew, and
    // some (townspeople) come to it with the flag set every time.
    if g.read_u32(this) & (1 | 0x40_0000) != 0 {
        return None;
    }
    joints_kept(g, this)
}

/// The same, hidden or not.
pub(crate) fn joints_kept(g: &mut dyn Guest, this: u32) -> Option<Vec<Mat4>> {
    let attr = g.read_u32(this);
    let skel = if attr & 0x2000 != 0 { g.read_u32(this + 0x120) } else { this };
    if skel == 0 {
        return None;
    }
    let (module, wnmat) = (g.read_u32(skel + 0x78), g.read_u32(skel + 0x164));
    if module == 0 || wnmat == 0 {
        return None;
    }
    let n = (g.read_u16(module + 2) as u32).min(64);
    Some((0..n).map(|j| mat4(g, wnmat + j * 64)).collect())
}

impl Ctx<'_> {
    /// Every game call of a trial.
    pub(crate) fn call_trial(&mut self, addr: u32, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
        self.quiet_reads = 0;
        if crate::live_fx::NOTED.contains(&addr) {
            self.note_fx(addr, int);
        }
        if addr == WEAPON_MAIN || addr == PLAYER_MOVE {
            let who = if addr == WEAPON_MAIN { int.first().copied().unwrap_or(0) as u32 } else { 0 };
            let word = self.read_u32(RANDOM);
            if let Some(t) = self.trial.as_mut() {
                t.dice.insert(who, word);
            }
        }
        if addr == DRAW_ENTRY {
            let this = int.first().copied().unwrap_or(0) as u32;
            if let Some(j) = live_pose::model(self, this) {
                let mut up = self.stack.iter().rev().map(|f| f.0);
                let who = std::array::from_fn(|_| up.next().unwrap_or(0));
                if let Some(t) = self.trial.as_mut() {
                    t.who.insert(this, who);
                    t.models.insert(this, j);
                }
            }
            return (0, Ps2F32::ZERO);
        }
        if let Some(f) = crate::plain(addr) {
            self.stack.push((addr, crate::snap::Args::new(int, float)));
            let r = f(self, int, float);
            self.stack.pop();
            return r;
        }
        self.call_checked(addr, int, float)
    }

    /// A system call in a trial: only the pad is read.
    pub(crate) fn system_trial(&mut self, addr: u32, name: &str, int: &[u64]) -> u64 {
        if name.starts_with("scePad") && !name.contains("Act") && !name.contains("Set") {
            let m = self.m();
            return m.plat.call(&mut m.ram, addr, int).unwrap_or(0);
        }
        if let Some(t) = self.trial.as_mut() {
            *t.skipped.entry(addr).or_default() += 1;
        }
        0
    }

    /// The objects in one of `WORK_MAN`'s groups (0 players, 4 weapons), a
    /// linked list of { next, object }.
    fn group(&mut self, n: u32) -> Vec<u32> {
        let mut v = Vec::new();
        let mut at = self.read_u32(WORK_MAN + n * 4);
        while at != 0 && v.len() < 256 {
            v.push(self.read_u32(at + 4));
            at = self.read_u32(at);
        }
        v
    }

    /// Where the enemies and people stand (`mPos`, `mPos_old`): the arena's
    /// camera frames the players and the enemies near them.
    fn others_moved(&mut self) -> Vec<(u32, u32)> {
        let mut v = Vec::new();
        for n in [1, 2, 3] {
            for w in self.group(n) {
                for base in [POS, POS_OLD] {
                    v.extend((0..3).map(|i| (w + base + 4 * i, self.read_u32(w + base + 4 * i))));
                }
            }
        }
        v
    }

    /// Whether a player and someone else move as one (grabs, finishers,
    /// carrying): each step places one by the other, so `Near` alone would
    /// pull them apart. The game never clears `mpHold`, so an old partner
    /// counts only while the two still point at each other, stand within
    /// reach, and the player is in none of the [`FREE`] states. That is true
    /// a little too often, which only costs time. In the chariot race the
    /// chariot, an object, places its rider.
    fn paired(&mut self) -> bool {
        self.read_u8(AREA_TYPE) == 1 || self.group(0).into_iter().any(|p| {
            let q = self.read_u32(p + HOLD);
            let free = self.read_u8(p + RNO) == 1 && FREE.contains(&self.read_u8(p + RNO + 1));
            !free && q != 0 && self.read_u32(q + HOLD) == p && {
                let mut far = 0.0f32;
                for at in [POS, POS + 4, POS + 8] {
                    far += (f32::from_bits(self.read_u32(p + at)) - f32::from_bits(self.read_u32(q + at))).powi(2);
                }
                far < REACH * REACH
            }
        })
    }

    /// What the others may set of the player and the camera as they move.
    fn settable(&mut self) -> Vec<(u32, u32)> {
        let mut at: Vec<u32> = CAM_FIELDS.step_by(4).collect();
        at.extend(self.group(0).into_iter().flat_map(|p| [p + FACING, p + FACING + 4]));
        at.into_iter().map(|a| (a, self.read_u32(a))).collect()
    }

    fn pushed(&mut self) -> Vec<(u32, u32)> {
        let at: Vec<u32> = self.group(0).into_iter().flat_map(|p| PUSHED.map(|o| p + o)).collect();
        at.into_iter().map(|a| (a, self.read_u32(a))).collect()
    }

    /// `set`: (address, before, after) of what they did set.
    /// `camera`: only its own fields, else only the players'.
    fn take_over(&mut self, set: &[(u32, u32, u32)], camera: bool) {
        for &(at, before, after) in set.iter().filter(|s| CAM_FIELDS.contains(&s.0) == camera) {
            let v = self.read_u32(at);
            let new = match at {
                CAM_FLAGS => (v & !(before & !after)) | (after & !before),
                a if CAM_FIELDS.contains(&a) && v != before => v,
                _ => after,
            };
            if new != v {
                self.write_u32(at, new);
            }
        }
    }

    /// The players' weapons, with the joints each goes by: its player's.
    fn held(&mut self) -> Vec<(u32, Option<Vec<Mat4>>)> {
        let players: Vec<_> = self.group(0).into_iter().map(|p| (p, joints(self, p + PL_MODEL))).collect();
        let mut v = Vec::new();
        for w in self.group(4) {
            let parent = self.read_u32(w + WEAPON_PARENT);
            if let Some(p) = players.iter().find(|p| p.0 == parent) {
                v.push((w, p.1.clone()));
            }
        }
        v
    }

    /// `led`: held by a player whom an object in use (a lever, a machine)
    /// moves after their own step; they stay where the wide trial had them.
    fn held_weapons(&mut self, led: &[u32], dice: &BTreeMap<u32, u32>) {
        let players = self.group(0);
        for w in self.group(4) {
            let held = players.contains(&self.read_u32(w + WEAPON_PARENT)) && !led.contains(&w);
            if self.read_u8(w + BE_FLAG) & 8 == 0 && (held || self.m().live_weapons.contains(&w)) {
                // What draws before it in the step is not in `Near`; a shield
                // just picked up sits in the hand at a random angle.
                if let Some(&word) = dice.get(&w) {
                    self.write_u32(RANDOM, word);
                }
                self.call(WEAPON_MAIN, &[w as i32 as i64 as u64], &[]);
            }
        }
    }

    fn places(&mut self) -> Vec<(u32, [f32; 3])> {
        self.group(0).into_iter().map(|w| (w, [0, 4, 8].map(|i| f32::from_bits(self.read_u32(w + POS + i))))).collect()
    }

    /// [`PUSHES`]: the same place ends exactly where the wide trial had it,
    /// another one (newer input) is moved by as much.
    fn push(&mut self, pushes: &[Push]) {
        for (w, p) in self.places() {
            let Some((_, from, to)) = pushes.iter().find(|x| x.0 == w) else { continue };
            for i in 0..3 {
                let v = if p[i] == from[i] { to[i] } else { p[i] + (to[i] - from[i]) };
                if v != p[i] {
                    self.write_u32(w + POS + 4 * i as u32, v.to_bits());
                }
            }
        }
    }

    /// What `classSYSTEM::main_loop` (0x1e9eb0) does from where the host
    /// stops it, waiting for the vertical blank, to where the tasks run. Its
    /// random word (0x4ec270) was turned before the wait: turning it again
    /// here would send every dropped weapon and hit reaction another way.
    /// Left out: the display copy and the lists of what to draw.
    fn trial_begin(&mut self) {
        let mut step = 1;
        // The game's own rule: in this mode every fifth frame counts twice.
        if self.read_u8(VIDEO_MODE) == 2 && self.read_u32(SYSTEM + 0x2bf4) % 5 == 0 {
            step = 2;
        }
        for a in FRAME_COUNTS {
            let v = self.read_u32(a);
            self.write_u32(a, v.wrapping_add(step));
        }
        let v = self.read_u32(SYSTEM + 0x2bf8);
        self.write_u32(SYSTEM + 0x2bf8, v.wrapping_add(1));
        if self.read_u32(FLAGS_STOP) & 0x8000_0000 == 0 {
            let v = self.read_u32(SYSTEM + 0x2bf4);
            self.write_u32(SYSTEM + 0x2bf4, v.wrapping_add(1));
        }
        self.write_u32(SYSTEM, 1);
        // The other write buffer, and all of its room for packets.
        let id = self.read_u8(SYSTEM + 0xa) ^ 1;
        self.write_u8(SYSTEM + 0xa, id);
        self.call(DISPLAY_LIST_CLEAR, &[(SYSTEM + DISPLAY_LIST) as u64, id as u64], &[]);
        let (from, to) = if id != 0 { (0x7a_0000, 0x91_8000) } else { (0x91_8000, 0xa9_0000) };
        self.write_u32(SYSTEM + 0x2bfc, from);
        self.write_u32(SYSTEM + 0x2c00, to);
        self.call(WBUF_SWAP, &[SYSTEM as u64], &[]);
        // The sounds the last step asked for start here (`classSNDSYS::move`),
        // and many draw a random pitch: the step's own draws come after
        // theirs. Only that part; what talks to the sound chip stays out.
        // A sound may wait for its channel's countdown (`check_vch`), which
        // the driver takes a step further first. The busy flags stay as they
        // are: they come from the sound chip.
        if self.read_u8(SOUND + SOUND_REQUESTS) != 0 {
            for i in 0..SOUND_CHANNELS {
                let at = SOUND + SOUND_WAIT + i * 0x40;
                let t = self.read_u8(at);
                if t != 0 && t != 255 {
                    self.write_u8(at, t - 1);
                }
            }
            self.call(crate::sound3d::SDT_EXTRACTION, &[SOUND as u64], &[]);
        }
        self.call(SCENE_SWAP, &[0x4d_3610, id as u64], &[]);
        self.call(PAD_MAIN, &[PAD as u64], &[]);
    }
}

/// What a wide trial hands to the near ones of the same step.
#[derive(Clone, Default)]
pub(crate) struct Carry {
    pushes: Vec<Push>,
    others: Others,
}

/// One trial on `m`, which comes back as it was: from the game's own
/// machine ([`Boot::live_with`]) or one beside it ([`crate::live_cost`]).
/// It runs on the frame bands the real step has ([`crate::Machine`]'s
/// `live_stack`); the undo puts those pages back too.
///
/// `steps` of the game run one after the other (more than one: where things
/// will be after the next step too), each with `input` called before it
/// (with 0, 1...) and `carry`'s entry of the same number. Returned per step:
/// what to carry to later trials, and the poses it ends in.
pub(crate) fn trial(mut m: Box<crate::Machine>, sched: &Arc<crate::Sched>, scope: Scope, steps: u32, carry: &[Carry], input: &mut dyn FnMut(&mut crate::Machine, u32)) -> (Box<crate::Machine>, Vec<Carry>, Option<(Vec<Poses>, Stats)>) {
    let Some((task, _)) = m.live_task else { return (m, Vec::new(), None) };
    let t0 = std::time::Instant::now();
    // Out of the machine: hooks and the drawing capture. Copied: the
    // little host state the game's step changes.
    if let Some(h) = m.hooks.as_mut() {
        h.trial_begin();
    }
    m.live_weapons.clear();
    let native = m.native.take();
    let writers = m.writers.take();
    let pads = m.plat.pads.clone();
    let spr = m.ram.spr.clone();
    let timers = m.timers;
    let (orbit_state, cam_ticks, cam_tick_no, lock_out, look_from) = (m.orbit_state, m.cam_ticks, m.cam_tick_no, m.lock_out, m.look_from);
    let (first_person, orbit, cam_mouse, latched, menu_calls) = (m.first_person, m.orbit, m.cam_mouse, m.crowd_latched, m.menu.calls.len());
    let (shared, skip, asks) = (m.camera_shared, m.skip_event, m.trial_asks);
    let (forced, quiet, task_seen) = (m.movie_forced, m.movie_quiet, m.live_task);
    let at = m.live_stack;
    m.ram.undo_begin();
    let mut ctx = Ctx { m: Some(m), tid: 0, turn: None, sched: Arc::clone(sched), in_handler: 1, quiet_reads: 0, last_read: 0, stack: Vec::new(), gen: 0, park: crate::snap::Park::Other, resume: None, pending: None, trial: Some(Box::default()) };
    let host = sor_sim::rt::swap_frame_state({
        // The steps' functions are called by `task_move_main`, one down.
        let depth = at.1 + u32::from(scope != Scope::Full);
        sor_sim::rt::FrameState::at(depth, BUDGET, crate::frame_top(at.0), crate::FRAME_BANDS)
    });
    let mut carries = Vec::with_capacity(steps as usize);
    let r = panic::catch_unwind(AssertUnwindSafe(|| {
        let mut ends = Vec::with_capacity(steps as usize);
        // The effects of every step are seen by the camera the trial starts
        // with, so that they differ by what moves in the world alone.
        let fx = scope != Scope::Near && ctx.m().live_fx.is_some();
        let seen_by = (mat4(&mut ctx, SCENE_WC), mat4(&mut ctx, SCENE_WS));
        for n in 0..steps {
            input(ctx.m(), n);
            let given = (ctx.m().orbit, ctx.m().cam_mouse);
            // A near trial's camera sees the others where the wide
            // trial of the same step had them.
            let Carry { mut pushes, others } = carry.get(n as usize).cloned().unwrap_or_default();
            let (mut seen, mut was, mut held, mut before, mut flags) = (Others::default(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
            let asked = scope;
            if fx {
                ctx.trial.as_mut().expect("a trial").fx = Some(Default::default());
                ctx.fx_side();
            }
            ctx.trial_begin();
            let scope = if scope == Scope::Near && ctx.paired() { Scope::Wide } else { scope };
            if fx {
                ctx.fx_first(scope == Scope::Full);
            }
            match scope {
                Scope::Full => {
                    ctx.call(TASK_MOVE_MAIN, &[task as u64], &[]);
                }
                Scope::Wide | Scope::Near => {
                    for (addr, int) in if scope == Scope::Wide { WIDE } else { NEAR } {
                        if scope == Scope::Near && *addr == crate::CAM_CTRL_MOVE {
                            for &(at, v) in &others.moved {
                                ctx.write_u32(at, v);
                            }
                            ctx.take_over(&others.set, true);
                        }
                        if scope == Scope::Wide {
                            match *addr {
                                // The controllers after the player's own move.
                                CTRL_MOVE if int[1] == 2 => was = ctx.settable(),
                                ENEMY_MOVE => {
                                    before = ctx.places();
                                    flags = ctx.pushed();
                                    held = ctx.held();
                                }
                                WEAPON_MOVE => {
                                    let now = ctx.held();
                                    seen.led = held.iter().filter(|h| !now.contains(h)).map(|h| h.0).collect();
                                }
                                PLAYER_RECALC => {
                                    pushes = before.iter().zip(ctx.places()).map(|(b, a)| (b.0, b.1, a.1)).collect();
                                    seen.pushed = flags.iter().zip(ctx.pushed()).filter(|(b, a)| b.1 != a.1).map(|(b, a)| (b.0, b.1, a.1)).collect();
                                }
                                crate::CAM_CTRL_MOVE => seen.set = was.iter().zip(ctx.settable()).filter(|(b, a)| b.1 != a.1).map(|(b, a)| (b.0, b.1, a.1)).collect(),
                                _ => {}
                            }
                        }
                        if *addr == AREA_MAIN && ctx.read_u32(AREA_WORD) & 0x20_0000 != 0 {
                            continue;
                        }
                        if *addr == ROUND_ITEMS && ctx.read_u32(EVENT_WORD) & 0x4000_4000 != 0 {
                            continue;
                        }
                        if scope == Scope::Near && *addr == PLAYER_MOVE {
                            if let Some(&word) = others.dice.get(&0) {
                                ctx.write_u32(RANDOM, word);
                            }
                        }
                        if *addr == HELD_WEAPONS {
                            ctx.held_weapons(&others.led, &others.dice);
                        } else if *addr == PUSHES {
                            ctx.push(&pushes);
                            ctx.take_over(&others.set, false);
                            for &(at, before, after) in &others.pushed {
                                let v = ctx.read_u32(at);
                                ctx.write_u32(at, (v & !(before & !after)) | (after & !before));
                            }
                        } else {
                            ctx.call(*addr, int, &[]);
                        }
                    }
                }
            }
            if scope == Scope::Wide {
                seen.moved = ctx.others_moved();
            }
            let models = ctx.trial.as_mut().map(|t| std::mem::take(&mut t.models)).unwrap_or_default();
            let poses = Poses::new(models, &[], &mut ctx);
            // Before the undo: the camera at the end of the step.
            let cam = crate::live_camera::read(ctx.m());
            let turn = cam.map(|c| crate::live_camera::turn(ctx.m(), given.0, given.1, &c)).unwrap_or_default();
            let fx = fx.then(|| match scope {
                Scope::Full => ctx.fx_read(),
                _ => ctx.fx_last((!crate::live_fx::own_camera()).then_some((&seen_by.0, &seen_by.1))),
            });
            seen.dice = ctx.trial.as_mut().map(|t| std::mem::take(&mut t.dice)).unwrap_or_default();
            ends.push(Poses { cam, turn, fx: fx.map(Arc::new), ..poses });
            carries.push(Carry { pushes, others: if asked == Scope::Wide { seen } else { others } });
        }
        ends
    }));
    sor_sim::rt::swap_frame_state(host);
    sor_sim::rt::set_loop_budget(u64::MAX);
    let notes = *ctx.trial.take().unwrap_or_default();
    let mut m = ctx.m.take().expect("a trial keeps the machine");
    let run_us = t0.elapsed().as_micros() as u64;
    let writes = m.ram.undo_all();
    m.ram.spr = spr;
    m.plat.pads = pads;
    m.timers = timers;
    (m.orbit_state, m.cam_ticks, m.cam_tick_no, m.lock_out, m.look_from) = (orbit_state, cam_ticks, cam_tick_no, lock_out, look_from);
    (m.first_person, m.orbit, m.cam_mouse, m.crowd_latched) = (first_person, orbit, cam_mouse, latched);
    m.menu.calls.truncate(menu_calls);
    (m.movie_forced, m.movie_quiet, m.live_task) = (forced, quiet, task_seen);
    (m.camera_shared, m.skip_event, m.trial_asks) = (shared, skip, asks);
    (m.native, m.writers) = (native, writers);
    if let Some(h) = m.hooks.as_mut() {
        h.trial_end();
    }
    let stats = Stats { run_us, undo_us: t0.elapsed().as_micros() as u64 - run_us, writes, skipped: notes.skipped, who: notes.who };
    match r {
        Ok(ends) => (m, carries, Some((ends, stats))),
        Err(e) => {
            let why = e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default();
            m.log.push(format!("[live] trial failed: {}\n", why.lines().next().unwrap_or("")));
            (m, carries, None)
        }
    }
}

impl Boot {
    /// Whether the game is in play, so that a trial means something: the
    /// last frame ran `task_move_main`, no event's script has it, and the
    /// area is not being left (the game task is on its way out: the next
    /// step moves nothing, so a trial would show a step that never comes).
    pub fn live_ready(&self) -> bool {
        self.state == RunState::Running
            && self.m.as_ref().is_some_and(|m| m.live_task.is_some_and(|t| t.1 == self.frames) && crate::transition::travel(m).in_area && m.ram.main[EVENT_WORD as usize + 3] & 0x40 == 0)
    }

    /// Where everything is heading: the poses the next step would end in
    /// with `pad` held, as far as `scope` runs it. The game is left as it
    /// was. `None` outside play, or when the trial failed.
    pub fn live(&mut self, scope: Scope, pad: PadInput) -> Option<(Poses, Stats)> {
        self.live_with(scope, &mut |m| m.plat.pads.set_input(0, pad))
    }

    /// [`Boot::live`] with the input set by the caller: `input` changes the
    /// machine's pads and camera settings (`orbit`, `cam_mouse`,
    /// `crowd_latched`), which are put back with the rest. A write to main
    /// memory in it needs [`crate::mem::Ram::touch`] first.
    pub fn live_with(&mut self, scope: Scope, input: &mut dyn FnMut(&mut crate::Machine)) -> Option<(Poses, Stats)> {
        if !self.live_ready() {
            return None;
        }
        let mut m = self.m.take()?;
        // Only the wide trial of this same step counts.
        let now = self.frames;
        let others = std::mem::take(&mut self.live_others);
        let carry = Carry {
            pushes: m.live_pushes.take().filter(|o| o.0 == now).map_or(Vec::new(), |o| o.1),
            others: if others.0 == now { others.1 } else { Others::default() },
        };
        let (mut m, mut after, r) = trial(m, &self.sched, scope, 1, &[carry], &mut |m, _| input(m));
        let after = after.pop().unwrap_or_default();
        self.live_others = (now, after.others);
        m.live_pushes = Some((now, after.pushes));
        self.m = Some(m);
        r.and_then(|(mut p, s)| Some((p.pop()?, s)))
    }

    /// Turns the note of what each step draws on or off (see
    /// [`Boot::drawn`]). It only reads.
    pub fn live_watch(&mut self, on: bool) {
        if let Some(m) = self.m.as_mut() {
            if on != m.live_drawn.is_some() {
                m.live_drawn = on.then(BTreeMap::new);
            }
        }
    }

    /// What the last whole step drew, and its camera: where a picture
    /// between the steps starts from.
    pub fn drawn(&mut self) -> Poses {
        let Some(m) = self.m.as_mut() else { return Poses::default() };
        let models = m.live_drawn.clone().unwrap_or_default();
        let props = m.live_props.clone();
        let cam = crate::live_camera::read(m);
        let noted = m.live_fx.clone();
        let mut g = crate::debug::RamGuest(&mut m.ram);
        let fx = noted.map(|n| std::sync::Arc::new(sor_native::live_fx::Fx { hud: crate::native::hud::pc::newest(), ..crate::live_fx::read(&mut g, &n) }));
        Poses { cam, fx, ..Poses::new(models, &props, &mut g) }
    }
}

/// The camera's (Ws, Wc) in memory.
pub(crate) fn camera(m: &mut crate::Machine) -> (Mat4, Mat4) {
    let mut g = crate::debug::RamGuest(&mut m.ram);
    (mat4(&mut g, SCENE_WS), mat4(&mut g, SCENE_WC))
}

impl Boot {
    /// The camera (Ws, Wc) the last step began with, which its frame's
    /// drawing was made with. Online that step may be one played again.
    pub fn camera_before(&self) -> Option<(Mat4, Mat4)> {
        self.m.as_ref()?.live_cam_was
    }
}

/// The model inside a work (`classOBJ_MODEL::mModel`).
const PL_MODEL: u32 = 0x50;

impl Boot {
    /// The first player's model address (`PartKey::instance`).
    pub fn player_model(&mut self) -> Option<u32> {
        let m = self.m.as_mut()?;
        let mut g = crate::debug::RamGuest(&mut m.ram);
        // `WORK_MAN_LIST` { mpNext, mpCh } of the players' group.
        let list = g.read_u32(WORK_MAN);
        let pl = if list == 0 { 0 } else { g.read_u32(list + 4) };
        (pl != 0).then_some(pl + PL_MODEL)
    }
}

/// The camera's (Ws, Wc) at share `a` of the way between `from` (after a
/// whole step) and a trial's `to`, mouse turning in full
/// ([`crate::live_camera::at`]).
pub fn camera_at(from: &Poses, to: &Poses, a: f32) -> (Mat4, Mat4) {
    camera_by(from, to, a, crate::live_camera::at)
}

/// The same for pictures at `n + a` one after another, eased
/// ([`crate::live_camera::Ease`]). `before`: the end of the step before as
/// it is known now.
pub fn camera_eased(ease: &mut crate::live_camera::Ease, n: u64, before: Option<&Poses>, from: &Poses, to: &Poses, a: f32) -> (Mat4, Mat4) {
    let end = before.and_then(|p| Some((p.cam?, p.turn)));
    camera_by(from, to, a, |f, t, turn, a| ease.picture(n, f, t, turn, a, end))
}

fn camera_by(from: &Poses, to: &Poses, a: f32, at: impl FnOnce(&crate::live_camera::Cam, &crate::live_camera::Cam, crate::live_camera::Turn, f32) -> crate::live_camera::Cam) -> (Mat4, Mat4) {
    use sor_native::interp::{look_at, mul, rigid_inverse, View};
    if let (Some(f), Some(t)) = (from.cam, to.cam) {
        let c = at(&f, &t, to.turn, a);
        let view = |c: &crate::live_camera::Cam| look_at(&View { pos: c.pos, target: c.target, up: c.up });
        if f.prj == t.prj {
            if let (Some(c), Some(f)) = (view(&c), view(&f)) {
                let go = mul(&c, &rigid_inverse(&f));
                return (mul(&go, &from.ws), mul(&go, &from.wc));
            }
        } else if crate::live_camera::cut(&f, &t, to.turn) {
            return (from.ws, from.wc);
        }
    }
    (matrix_at(&from.ws, &to.ws, a), matrix_at(&from.wc, &to.wc, a))
}

/// Without a placed camera, or while its view angle changes: along the
/// rigid move between the matrices, a small other change straight, and the
/// first across a cut.
fn matrix_at(a: &Mat4, b: &Mat4, t: f32) -> Mat4 {
    use sor_native::interp::{lerp_mat, ws_between, ws_move};
    if t <= 0.0 || a == b {
        return *a;
    }
    if ws_move(a, b).is_some() {
        return if t >= 1.0 { *b } else { ws_between(a, b, t).unwrap_or(*a) };
    }
    let (diff, size) = a.iter().flatten().zip(b.iter().flatten()).fold((0.0f32, 0.0f32), |(d, s), (x, y)| (d + (x - y) * (x - y), s + x * x));
    if diff < size * 0.0025 {
        lerp_mat(a, b, t.min(1.0))
    } else {
        *a
    }
}
