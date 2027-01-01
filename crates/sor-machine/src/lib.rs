//! The boot runtime: joins the ported game code (`sor-sim`) and the Sony
//! library replacements (`sor-platform`) into one running console.
//!
//! * [`Machine`] is the whole guest: RAM, scratchpad, frame regions and the
//!   platform. Exactly one host thread holds it at a time.
//! * Every guest thread (the ELF's main thread and each `CreateThread`) runs
//!   on its own host thread, because translated code keeps its call stack
//!   on the host stack. When the kernel model says another thread runs, the
//!   machine is handed over a channel and the old host thread blocks: only
//!   one guest thread ever runs, in the order the kernel decides, so the run
//!   is deterministic.
//! * When every guest thread waits, the machine goes back to the host loop,
//!   which moves time one VBlank ([`Boot::frame`]), collects GS packets and
//!   hands the machine back.
//!
//! Calls are routed by retail address: a ported function from
//! `sor_sim::gen::REGISTRY`, else a platform entry, else the call is
//! reported as unported (see [`Report`]).

#![forbid(unsafe_code)]

mod fibers;
pub mod blood_limit;
pub mod slow_parts;
pub mod tick_log;
pub mod fades;
pub mod fight_log;
pub mod comfort;
pub mod subtitles;
pub mod stats;
pub mod ctors;
pub mod delta;
pub mod debug;
pub mod story_trace;
pub mod octavian;
pub mod travel;
pub mod minimap;
pub mod fxforce;
pub mod difficulty;
pub mod enemies;
pub mod coop_stats;
pub mod coop_look;
pub mod coop;
pub mod coop_title;
pub mod cheats;
pub mod boss_rush;
pub mod coop_modes;
pub mod arena_tips;
pub mod trial;
pub mod arena_catalog;
pub mod arena_file;
pub mod arena_ground;
pub mod arena_maker;
pub mod weekly;
pub mod arena_mix;
pub mod team_fights;
pub mod parry;
pub mod guard_alarm;
pub mod guard_notice;
pub mod guard_sight;
pub mod vr_physical;
pub mod pause_screen;
pub mod title_screen;
pub mod hud_census;
pub mod disc;
pub mod footsteps;
pub mod haptics;
pub mod live;
pub mod live_pose;
pub mod live_fx;
pub mod live_camera;
pub mod live_cost;
pub mod rate_test;
pub mod hooks;
pub mod import;
pub mod iop;
pub mod mem;
mod movie_wait;
pub mod native;
pub mod pcboot;
pub mod pcsave;
pub mod pctext;
pub mod pcterms;
pub mod savedir;
pub mod shelf;
pub mod snap;
pub mod rewind;
pub mod exits;
pub mod transition;
pub mod screen_fx;
pub mod sound3d;
pub mod vram_tex;
pub mod wide_cull;
pub mod writers;

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::panic::{self, AssertUnwindSafe};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant};
use std::sync::{Arc, Mutex, OnceLock};

use sor_platform::cdvd::Disc;
use sor_platform::kernel::{ThreadStatus, MAIN_THREAD};
use sor_platform::mpeg;
use sor_platform::platform::{self, Event};
use sor_platform::Platform;
use sor_ps2::Ps2F32;
use sor_sim::gen::GenFn;
use sor_sim::guest::Guest;

pub use mem::Ram;
use mem::{classify, Region, FRAMES_BASE, FRAMES_END, FRAME_REGION};

/// `$gp` the retail crt0 sets (0x100198: `lui a0,0x4c; addiu a0,a0,-0x7590`).
pub const GAME_GP: u32 = 0x004b_8a70;
/// `main` (0x133670), what crt0 calls after its setup.
pub const MAIN: u32 = 0x0013_3670;
/// crt0 passes `main(*(int*)0x4b2080, (char**)0x4b2084)`.
pub const ARGC_ADDR: u32 = 0x004b_2080;

/// `classMESSAGE::set(...)`, which opens a message box.
const MESSAGE_SET: u32 = 0x0021_8760;
/// `classSAVELOAD` fields: the error flag and the message timer.
const SAVELOAD_ERR_PROC_FLAG: u32 = 0xa;
const SAVELOAD_MSG_TIMER: u32 = 0x16;

/// Host stack for each guest thread: translated frames are large.
const HOST_STACK: usize = 256 * 1024 * 1024;

/// What the run has met that the port does not cover yet.
#[derive(Debug, Default, Clone)]
pub struct Report {
    /// Calls to addresses that are neither ported nor platform entries:
    /// address -> times called.
    pub unported: BTreeMap<u32, u64>,
    /// Ported functions on the boot path that `PORT_STATUS.md` does not
    /// list as verified: address -> (name, status).
    pub unverified: BTreeMap<u32, (String, String)>,
    /// Platform stubs called: address -> times.
    pub stubs: BTreeMap<u32, u64>,
    /// Guest calls made, in total.
    pub calls: u64,
    /// Distinct functions run.
    pub seen: BTreeSet<u32>,
    /// Bit per code word already in `seen` (a cheap check before the set,
    /// which every guest call would otherwise walk).
    pub seen_bits: Vec<u64>,
}

impl Report {
    /// Whether `addr` is in `seen` (false when only the set would know).
    #[inline]
    pub fn has_seen(&self, addr: u32) -> bool {
        let i = (addr >> 2) as usize;
        self.seen_bits.get(i / 64).is_some_and(|w| w & (1 << (i % 64)) != 0)
    }
    /// Adds `addr` to `seen`; true the first time.
    #[inline]
    pub fn first_call(&mut self, addr: u32) -> bool {
        let i = (addr >> 2) as usize;
        if let Some(w) = self.seen_bits.get(i / 64) {
            if w & (1 << (i % 64)) != 0 {
                return false;
            }
        }
        let new = self.seen.insert(addr);
        if let Some(w) = self.seen_bits.get_mut(i / 64) {
            *w |= 1 << (i % 64);
        }
        new
    }
}

/// The whole guest.
pub struct Machine {
    pub ram: Ram,
    pub plat: Platform,
    pub report: Report,
    /// `printf` lines not yet taken by the host.
    pub log: Vec<String>,
    /// Verbose call trace (first-call of each function) when set.
    pub trace_first_calls: bool,
    /// EE timer counters `T0..T3_COUNT` (0x10000000 + 0x800 * n).
    pub timers: [u32; 4],
    /// Menu cursor probe for mouse menus (host input layer).
    pub menu: MenuProbe,
    /// PC option, set by the host for a tick: skip the running in-engine
    /// cutscene even where the game would not allow it (see
    /// [`EV_SCHEDULER_MAIN`]).
    pub skip_event: bool,
    /// Native mouse look for the coming tick (see [`CamMouse`]); `None`
    /// leaves the camera to the pad.
    pub cam_mouse: Option<CamMouse>,
    /// PC orbit camera (see [`OrbitIn`]): `Some` replaces the game's
    /// follow camera with a free orbit around the player; the host sets
    /// this tick's turn in it. `None` keeps the original camera.
    pub orbit: Option<OrbitIn>,
    /// Several copies of the game keep in step (online): the camera goes
    /// only by what is in the game's memory.
    pub camera_shared: bool,
    /// Tests: the orbit camera's view turned on the spot by this many
    /// radians (the place it looks from stays the same).
    pub look_aside: Option<f32>,
    /// Where it looks from and to since the test began.
    look_from: Option<([f32; 3], [f32; 3])>,
    /// The orbit's own state while it has the camera.
    pub orbit_state: Option<OrbitState>,
    /// PC first-person mode (needs `orbit`): the camera sits at the
    /// player's eyes, looking where the orbit looks, and the body stays
    /// drawn (arms, weapon, shield). See [`Ctx::fp_eye`].
    pub first_person: bool,
    /// Host request: record the player's lock-on target each frame into
    /// [`Machine::lock_out`] (marker, lock-on toggle). Reads only.
    pub lock_watch: bool,
    /// The player's lock-on target as of the last camera frame.
    pub lock_out: Option<LockOut>,
    /// PC hold/toggle options (lock-on R1, crouch L2): the game pad bits
    /// (`PAD_DATA::On` layout, R1 0x800, L2 0x100) latched for the game but
    /// not held by the player this tick. The crowd meter then still drains
    /// (see [`AUDIENCE_MOVE`]), as it would for a player not holding them.
    /// 0 = nothing latched (the original).
    pub crowd_latched: u32,
    /// The orbit stands aside for a first-person view (the mouse look then
    /// goes to the game's own camera, so this is part of the game's state).
    pub orbit_aside: bool,
    /// Online: what each player asks of Gladiator's Trial's pick card this
    /// frame ([`trial::ask`]; 0 = nothing), as their input carries it.
    pub trial_asks: [u16; 4],
    /// The orbit camera at its last two game frames (previous, latest),
    /// for the renderer to blend between at display rate. Cleared when
    /// the orbit hands back.
    pub cam_ticks: [Option<CameraTick>; 2],
    cam_tick_no: u64,
    /// A movie-seen bit set for a PC movie skip, put back when the movie
    /// task ends: (word address, bit).
    movie_forced: Option<(u32, u32)>,
    /// Ticks since the game last asked for a movie frame (host only, not in
    /// snapshots; see [`transition::covered`]).
    pub movie_quiet: u32,
    /// How long the movie player has waited for data (`movie_wait`).
    movie_wait: movie_wait::Waited,
    /// [`plain`] of the functions called lately, by a few bits of their
    /// address: the whole table is spread over 2 MB, and a call that looks
    /// there mostly waits for memory.
    near: Box<[(u32, Option<GenFn>); NEAR]>,
    /// Skip the console-only boot screens (see [`pcboot`]).
    pub pc_boot: Option<pcboot::PcBoot>,
    /// The save screens' memory-card messages speak of the save folder
    /// (see [`pctext`]); on whenever the card is a save folder.
    pub pc_text: bool,
    /// What the messages' controller words mean on the PC while keyboard
    /// and mouse are in use (see [`pcterms`]); `None` keeps the game's.
    pub pc_terms: Option<pcterms::Terms>,
    pc_terms_state: pcterms::State,
    /// Inside a save step whose messages are hidden (the PC boot's card
    /// check, [`pcsave`]).
    quiet_messages: bool,
    /// Inside the PC boot's card check (`SAVELOAD_BOOT`); no snapshots then.
    in_boot_check: bool,
    /// The difficulty feature chose a level that is written again at the
    /// next `classSAVEDATA::reset` (see [`difficulty`]); no snapshots then,
    /// since the hook's state is not in them.
    pub difficulty_unsettled: bool,
    /// PC saving: the playthrough's save file (see [`pcsave`]).
    pub pc_save: pcsave::PcSave,
    /// Call hooks (mods, engine features), see [`hooks`]. `None`: none.
    pub hooks: Option<Box<hooks::Hooks>>,
    /// A debug warp that changes the character first (see
    /// [`debug::warp`]); `None` until a warp needs it.
    pub warp_player: Option<debug::WarpPlayer>,
    /// Native renderer capture (see [`native`]); `None` unless `SOR_NATIVE`
    /// turns a system on.
    pub native: Option<native::Capture>,
    /// Movies the PC way (F1 Movies, not "PS2 way"): the decoder hands its
    /// pictures to the native movie item (`native::movie_item`) instead of
    /// writing IPU macroblocks into guest memory. Only while the native
    /// capture owns movies; otherwise the PS2 way.
    pub pc_movies: bool,
    /// Who wrote each line of guest memory (see [`writers`]); `None`
    /// unless a tool or `SOR_WRITERS` turns it on.
    pub writers: Option<Box<writers::Writers>>,
    /// `classGAME_TASK` and the frame its step of play last ran in (see
    /// [`live`]).
    live_task: Option<(u32, u64)>,
    /// Where that step ran: the guest thread, and how many translated calls
    /// were active on it. The game keeps pointers to locals from one step
    /// to the next (a boss's table of attacks), which only a trial at the
    /// same place reads and writes as the step does.
    live_stack: (i32, u32),
    /// How the others moved the players in the step's wide trial, and the
    /// frame it followed (see `live::PUSHES`).
    live_pushes: Option<(u64, Vec<live::Push>)>,
    /// The frame running ([`Boot::frames`]).
    frame_no: u64,
    /// The joints of each model the last step drew, while pictures between
    /// the steps are wanted ([`Boot::live_watch`]).
    live_drawn: Option<std::collections::BTreeMap<u32, live_pose::ModelPose>>,
    /// Weapon-list objects a near trial moves besides those the players
    /// hold (a prop in a VR hand). Set by the trial's hooks.
    pub live_weapons: Vec<u32>,
    /// The camera (Ws, Wc) as the last step found it, while [`live`]
    /// watches: a frame's drawing is made with it.
    live_cam_was: Option<(sor_native::items::Mat4, sor_native::items::Mat4)>,
    /// Props the last step moved after it drew them: (work, where it was
    /// drawn, where it is). See `vr_physical`.
    pub live_props: Vec<(u32, sor_native::items::Mat4, sor_native::items::Mat4)>,
    /// The same for its effects ([`live_fx`]).
    live_fx: Option<live_fx::Noted>,
}


/// `classPAD::input_data` (0x12c830): the shared helper every menu calls
/// each frame to step its cursor. The host watches it to learn which menu
/// is up and where its cursor is, and can set the cursor from the mouse.
pub const MENU_INPUT: u32 = 0x0012_c830;

/// `classEVENT::ev_scheduler_main` (0x2aba00): runs an in-engine cutscene
/// each frame. It skips the scene when the event-running flag (bit
/// 0x40000000 of the system word at 0x4ea16c) is set, Start is in the pad
/// trigger word (bit 8 of 0x4bd2f4) and the scene is not marked
/// unskippable (bit 0x8000 of `this + 0x284`). For a PC skip the host sets
/// [`Machine::skip_event`]; around that call all three are made true, and
/// put back afterwards, so the game runs its own skip (fade out, jump to
/// the scene's end).
pub const EV_SCHEDULER_MAIN: u32 = 0x002a_ba00;
/// `classMOVIE_TASK::task_move` (0x308ca0): plays a whole movie in one call,
/// fetching each frame with `Cms_MovieGetFrame` (0x30edc0). It reads Start
/// (bit 8 of the pad repeat word 0x4bd2fc) each frame, but skips only when
/// the movie's bit in the movie-seen flags (`SYSDATA::mMovie_flag`,
/// 0x551a44, indexed by the movie number at 0x4be2da) is set, so a first
/// viewing cannot be skipped. For a PC skip, while
/// [`Machine::skip_event`] is held the bit is set at each frame fetch, and
/// put back when `task_move` returns, so the game runs its own skip and
/// the saved flags are not changed.
const MOVIE_TASK_MOVE: u32 = 0x0030_8ca0;
const MOVIE_GET_FRAME: u32 = 0x0030_edc0;
const MOVIE_NO: u32 = 0x004b_e2da;
const MOVIE_SEEN: u32 = 0x0055_1a44;
const SYS_FLAGS: u32 = 0x004e_a16c;
const PAD_TRG: u32 = 0x004b_d2f4;

/// `classAUDIENCE::move` (0x1fca30, called by `classCOLOSSEUM::move` on the
/// crowd at 0x4fe920): every 180 frames in which no pad button is held
/// (`PAD_DATA::On` of pad 1, 0x4bd2ec, is 0) the crowd meter
/// (`this + 0xc98`) drops by a tenth. The PC lock-on toggle holds the
/// game's R1 for as long as it is latched, so the meter would never drain
/// in a fight; the crouch toggle holds L2 the same way. While
/// [`Machine::crowd_latched`] has bits, the call sees On without them
/// (put back after it), so only buttons the player really
/// holds stop the drain, as with the original's hold-to-lock.
pub const AUDIENCE_MOVE: u32 = 0x001f_ca30;
const PAD_ON: u32 = 0x004b_d2ec;
/// R1 and L2 in the game's pad words (for [`Machine::crowd_latched`]).
pub const PAD_R1: u32 = 0x0800;
pub const PAD_L2: u32 = 0x0100;

/// The camera controller (`CAMERA_CTRL`).
pub const CAM_CTRL: u32 = 0x0052_3230;
/// `classCAMERA_CTRL::move` (0x269450) reads the right stick each frame
/// through `classPAD::analog_get` (0x12ceb0) into `mPad_analog_rx/ry`
/// (+0xec/+0xee), smooths it into `mCam_analog_rx/ry` (+0xf4/+0xf6), and the
/// camera types turn by `-mCam_analog_rx >> 3` angle units (4096 a turn) a
/// frame and pitch to an offset set by `mCam_analog_ry`. Native mouse look
/// writes both fields after the read: the yaw as an exact angle step for
/// this frame (no smoothing, no full-tilt limit) and the pitch as a held
/// offset, with the right-stick direction bits in `mPad_key_on` (+0xe0:
/// 0x1000 up, 0x2000 down, 0x4000 / 0x8000 sideways) that the types test.
pub const CAM_CTRL_MOVE: u32 = 0x0026_9450;
pub const PAD_ANALOG_GET: u32 = 0x0012_ceb0;

/// `classCAMERA::set` (0x146f90): with type 0 it aims the camera from
/// `mPos` (+0x00) at `mTgt` (+0x10), works out `mDir_x/y` (+0x20/+0x22,
/// which the player's movement is steered by) and builds the view matrix.
/// `classCAMERA_CTRL::move` calls it once a frame, last. The orbit camera
/// writes its own position and target just before that call, so the view,
/// the camera angles and the controls all follow the orbit, and the game's
/// camera picks up from there again whenever the orbit hands back.
pub const CAM_SET: u32 = 0x0014_6f90;
/// `classCAMERA_CTRL::free_move` (0x2677e0): the camera used wherever the
/// stage gives no camera data. It ends with `classCAMERA::set` type 1
/// (place the camera from `mDir_x/y` and `mDist` around `mTgt`); the orbit
/// turns that call into type 0 with its own position and puts `mDist` and
/// `mType` back after it, so the game's free camera keeps its own state.
pub const CAM_FREE_MOVE: u32 = 0x0026_77e0;
/// `GetPlayer`-style lookup: `0x16e300(0x4e69e0, 0, 0)` is the player.
const GET_PLAYER: u32 = 0x0016_e300;
const PLAYER_LIST: u32 = 0x004e_69e0;
/// `classPLAYER::mPos`.
const PL_POS: u32 = 0x90;
/// The game's camera options: bit 0 inverts sideways, bit 1 up/down.
const CAM_INVERT: u32 = 0x0055_140d;

/// One tick's turn for the orbit camera, in radians. `yaw` positive turns
/// the view right, `pitch` positive tilts it up. The mouse part is exact;
/// the stick part follows the game's own camera-invert options.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct OrbitIn {
    pub yaw: f32,
    pub pitch: f32,
    pub stick_yaw: f32,
    pub stick_pitch: f32,
}

/// The orbit camera: angles around the target (radians; pitch positive
/// with the camera below the target, looking up), distance and the
/// smoothed target point.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct OrbitState {
    pub yaw: f32,
    pub pitch: f32,
    pub dist: f32,
    pub tgt: [f32; 3],
    pub lift: f32,
    /// Distance actually used this frame: `dist`, or less where a wall or
    /// the floor stands between the target and the camera.
    pub reach: f32,
    /// The player's position last frame, the smoothed run lead (x, z) and
    /// the extra distance the lock-on framing adds.
    pub prev: [f32; 3],
    pub lead: [f32; 2],
    pub extra: f32,
    /// The player object and the area (`Global` area number) the orbit
    /// was started for: a new area, a Continue or a loaded game starts it
    /// again from the game's own camera, so it never carries the old
    /// place's view (or its wall distance) into a different room.
    pub pl: u32,
    pub area: u16,
    /// First person: the look's own up/down angle (radians, up positive),
    /// level by default; the orbit's pitch looks down onto the player.
    pub fp_pitch: f32,
}

/// The camera at one game frame, as the orbit placed it. `fov_y` is
/// `classCAMERA::mFov` (+0x3c) as the game stores it; `up` is world up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraTick {
    pub tick: u64,
    pub pos: [f32; 3],
    pub target: [f32; 3],
    pub up: [f32; 3],
    pub fov_y: f32,
}

impl Machine {
    /// The orbit camera's previous and latest game frames, when it has the
    /// camera and has placed it twice in a row.
    pub fn camera_ticks(&self) -> Option<[CameraTick; 2]> {
        match self.cam_ticks {
            [Some(a), Some(b)] => Some([a, b]),
            _ => None,
        }
    }
}

/// The player's lock-on target: the object, its position and whether the
/// lock-on button is held.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LockOut {
    pub target: u32,
    pub pos: [f32; 3],
    pub held: bool,
    /// The target's life and full life (`classCHARACTER::mLife`,
    /// `mLife_max`), when it is a character with a life to show.
    pub life: Option<(i16, i16)>,
}

/// `classPLAYER::mpLockon` (the object the player faces and strikes) and
/// `mPad_custom.On` (+0x7ec), whose bit 0x10000 is the lock-on button
/// (R1 in the default layout: `Pl_lockon_ck` holds the lock-on stance on
/// it).
const PL_LOCKON: u32 = 0x6d8;
const PL_PAD_ON: u32 = 0x7ec;
/// `classCHARACTER::mLife` / `mLife_max` (i16) of the lock-on target.
const TARGET_LIFE: u32 = 0x382;
const TARGET_LIFE_MAX: u32 = 0x380;
/// `classWORK_CORE::mCondition` (u64) of the player.
const PL_CONDITION: u32 = 0x20;
/// The conditions `Pl_parts_disp_control` hides the player's model for
/// (first person, throw aim, peeping).
const PL_HIDDEN_VIEW: u64 = 0x0010_0000_0800_1000;
/// The player's camera request flags (bit 4: first-person eye view).
const PL_CAM_FLAG: u32 = 0x0052_33a4;
const PAD_LOCKON: u32 = 0x1_0000;
/// First person: the player's head joint (`mModel.mpWmat` index), and the
/// eye point from it (game units, ~1 cm).
const FP_HEAD_JOINT: u32 = 10;
const FP_EYE_FORWARD: f32 = 6.0;
const FP_EYE_UP: f32 = 4.0;
const FP_PITCH_LIMIT: f32 = 1.25;
/// The game's perspective matrix (`DAT_004d3930`, rows of 4 floats) that
/// `Vu0_rot_trans_pers_NClip` (0x132d50) projects with.
const PERS: u32 = 0x004d_3930;

impl Machine {
    /// Projects a world point with the game's current perspective matrix,
    /// as `Vu0_rot_trans_pers_NClip` does, to the picture: (0, 0) top left,
    /// (1, 1) bottom right. `None` behind the camera or off the picture.
    /// Reads memory only.
    pub fn project(&mut self, p: [f32; 3]) -> Option<(f32, f32)> {
        project_with(&self.screen_matrix(), p)
    }

    /// The world-to-screen matrix [`Machine::project`] goes by.
    pub fn screen_matrix(&mut self) -> [[f32; 4]; 4] {
        let mut rows = [[0f32; 4]; 4];
        for (r, row) in rows.iter_mut().enumerate() {
            let b = self.ram.read_n::<16>(PERS + 16 * r as u32);
            for (i, v) in row.iter_mut().enumerate() {
                *v = f32::from_le_bytes([b[4 * i], b[4 * i + 1], b[4 * i + 2], b[4 * i + 3]]);
            }
        }
        rows
    }
}

/// [`Machine::project`] with a given world-to-screen matrix.
pub fn project_with(rows: &[[f32; 4]; 4], p: [f32; 3]) -> Option<(f32, f32)> {
    let c = |i: usize| rows[0][i] * p[0] + rows[1][i] * p[1] + rows[2][i] * p[2] + rows[3][i];
    let w = c(3);
    if !(w > 1e-3) {
        return None;
    }
    // GS coordinates; the picture is 512 x 224 from (0x700, 0x790).
    let x = (c(0) / w - 1792.0) / 512.0;
    let y = (c(1) / w - 1936.0) / 224.0;
    ((0.0..=1.0).contains(&x) && (0.0..=1.0).contains(&y)).then_some((x, y))
}

/// `Obstruct_check_near(pWork, pos0, pos1, opt_flag, is_pos)` (0x276a20):
/// tests the segment against the stage's walls and floors (`opt_flag` 3,
/// no objects) and stores the hit nearest `pos1` in `is_pos`; nonzero on a
/// hit.
const OBSTRUCT_CHECK_NEAR: u32 = 0x0027_6a20;
/// How far in front of a wall the orbit camera stops, and the closest it
/// comes to the target.
const ORBIT_WALL_GAP: f32 = 25.0;
/// `Global`'s current area number (`classSAVEDATA::set_next_area` writes
/// it), and how far the player may move in one frame before the orbit
/// treats it as a teleport (a door, a respawn) and starts again.
const ORBIT_AREA_NO: u32 = 0x004b_e2e8;
const ORBIT_TELEPORT: f32 = 400.0;
const ORBIT_MIN_REACH: f32 = 40.0;
/// The least distance kept to a wall when there is no room for the two
/// above.
const ORBIT_WALL_SKIN: f32 = 6.0;

/// Whether the orbit camera keeps out of the walls and posts as they are
/// drawn, not only the game's own (`SOR_ORBIT_DRAWN=0`: as before).
fn orbit_drawn_walls() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_ORBIT_DRAWN").map_or(true, |v| v != "0"))
}

/// Whether the orbit camera always stays on the player's side of a wall
/// (`SOR_ORBIT_WALL=0`: the old way, which could end up behind it).
fn orbit_wall_keep() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("SOR_ORBIT_WALL").map_or(true, |v| v != "0"))
}

/// How far (0 to 1) the orbit target moves back towards the player so that
/// the camera gets `want` of room: `at_target` and `at_player` are the free
/// distances behind the two.
fn orbit_pull_back(at_target: f32, at_player: f32, want: f32) -> f32 {
    if at_target >= want || at_player <= at_target {
        0.0
    } else {
        ((want - at_target) / (at_player - at_target)).clamp(0.0, 1.0)
    }
}

/// Lowest and highest the orbit tilts (radians): 65 degrees down onto the
/// player, 25 degrees up from below.
const ORBIT_PITCH_DOWN: f32 = -1.13;
const ORBIT_PITCH_UP: f32 = 0.44;

/// Mouse look for one tick.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CamMouse {
    /// Yaw step this tick, in angle units (4096 a turn); positive turns right.
    pub yaw: i32,
    /// Pitch offset, in right-stick units (-128 up .. 128 down).
    pub pitch: i16,
}

/// One `input_data` call: the cursor a menu has after this frame's step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MenuCall {
    /// The function that called `input_data` and its first argument
    /// (`this` for a member function).
    pub caller: u32,
    pub caller_this: u32,
    pub cursor: i32,
    pub min: i32,
    pub max: i32,
}

/// Host side of the menu probe.
#[derive(Debug, Default, Clone)]
pub struct MenuProbe {
    /// The last call this frame; the host clears it before each frame.
    pub seen: Option<MenuCall>,
    /// A cursor the host wants, applied to the next matching call
    /// (same caller and range) in place of its result, then cleared.
    pub set: Option<MenuCall>,
    /// Functions to watch (menus that step their cursor only on a key
    /// press): each call is noted in `calls` with its first argument.
    pub watch: Vec<u32>,
    /// Calls to `watch`ed functions this frame: (address, first argument).
    pub calls: Vec<(u32, u32)>,
}

/// Timer `n` whose COUNT register is at `addr`.
fn timer_of(addr: u32) -> Option<usize> {
    match addr {
        0x1000_0000 | 0x1000_0800 | 0x1000_1000 | 0x1000_1800 => Some(((addr >> 11) & 3) as usize),
        _ => None,
    }
}

impl Machine {
    /// Sets what the messages' controller words say (see [`pcterms`]) and
    /// rewrites the loaded messages to match; `None` puts the game's back.
    pub fn set_pc_terms(&mut self, terms: Option<pcterms::Terms>) {
        if self.pc_terms != terms {
            self.pc_terms = terms;
            pcterms::apply(self, None);
        }
    }

    pub fn new() -> Self {
        Machine {
            ram: Ram::new(),
            plat: Platform::new(GAME_GP),
            report: Report { seen_bits: vec![0; (0x0080_0000 >> 2) / 64], ..Report::default() },
            log: Vec::new(),
            trace_first_calls: false,
            pc_boot: None,
            pc_text: false,
            pc_terms: None,
            pc_terms_state: Default::default(),
            quiet_messages: false,
            in_boot_check: false,
            difficulty_unsettled: false,
            pc_save: Default::default(),
            timers: [0; 4],
            menu: MenuProbe::default(),
            skip_event: false,
            movie_forced: None,
            near: Box::new([(u32::MAX, None); NEAR]),
            movie_quiet: u32::MAX,
            movie_wait: Default::default(),
            cam_mouse: None,
            orbit: None,
            camera_shared: false,
            look_aside: None,
            look_from: None,
            orbit_state: None,
            first_person: false,
            lock_watch: false,
            lock_out: None,
            crowd_latched: 0,
            orbit_aside: false,
            trial_asks: [0; 4],
            cam_ticks: [None; 2],
            cam_tick_no: 0,
            hooks: None,
            warp_player: None,
            native: None,
            pc_movies: false,
            writers: None,
            live_task: None,
            live_stack: (0, 0),
            live_pushes: None,
            frame_no: 0,
            live_drawn: None,
            live_weapons: Vec::new(),
            live_props: Vec::new(),
            live_cam_was: None,
            live_fx: None,
        }
    }
}

impl Default for Machine {
    fn default() -> Self {
        Self::new()
    }
}

/// Port status, from `PORT_STATUS.md`, keyed by address: (name, result).
pub type StatusTable = HashMap<u32, (String, String)>;

/// Reads the "Registered ports" table of `PORT_STATUS.md`.
pub fn parse_port_status(text: &str) -> StatusTable {
    let mut t = HashMap::new();
    for line in text.lines() {
        let cols: Vec<&str> = line.split('|').map(str::trim).collect();
        if cols.len() < 10 {
            continue;
        }
        let Some(a) = cols[1].trim_matches('`').strip_prefix("0x") else {
            continue;
        };
        let Ok(addr) = u32::from_str_radix(a, 16) else {
            continue;
        };
        let result = cols[cols.len() - 2].to_string();
        t.insert(addr, (cols[2].to_string(), result));
    }
    t
}

fn registry() -> &'static HashMap<u32, GenFn> {
    static R: OnceLock<HashMap<u32, GenFn>> = OnceLock::new();
    R.get_or_init(|| {
        let mut m = HashMap::new();
        // Reviewed ports come first in REGISTRY and win at the same address.
        for p in sor_sim::gen::REGISTRY.iter().chain(pending()) {
            m.entry(p.addr).or_insert(p.run);
        }
        m
    })
}

/// Code words the flat table of [`ported`] covers (the game's code ends
/// near 0x41f000).
const PORT_WORDS: usize = 0x0042_0000 / 4;

/// The port of the function at `addr`: [`registry`] as a flat table, since
/// every game call looks its function up.
#[inline]
fn ported(addr: u32) -> Option<GenFn> {
    static T: OnceLock<Box<[Option<GenFn>]>> = OnceLock::new();
    let t = T.get_or_init(|| {
        let mut v = vec![None; PORT_WORDS];
        for (a, f) in registry() {
            if a % 4 == 0 && (*a as usize) / 4 < PORT_WORDS {
                v[*a as usize / 4] = Some(*f);
            }
        }
        v.into_boxed_slice()
    });
    if addr % 4 == 0 && (addr as usize) / 4 < PORT_WORDS {
        return t[addr as usize / 4];
    }
    registry().get(&addr).copied()
}

/// Functions whose calls do more than run the port (see
/// [`Ctx::call_checked`], `call_inner` and `native_begin`): every function
/// one of those compares `addr` with belongs here or in the lists
/// [`plain`] adds, or its check never runs.
const CHECKED: &[u32] = &[
    movie_wait::NO_DATA,
    movie_wait::WAIT_SEMA,
    EV_SCHEDULER_MAIN,
    MOVIE_GET_FRAME,
    AUDIENCE_MOVE,
    CAM_SET,
    pctext::SET_DATA,
    MOVIE_TASK_MOVE,
    MENU_INPUT,
    PAD_ANALOG_GET,
    native::FRAME_TO_STENCIL,
    mpeg::SCE_MPEG_DEMUX_PSS_RING,
    mpeg::SCE_MPEG_GET_PICTURE,
    MESSAGE_SET,
    live::TASK_MOVE_MAIN,
    live::DRAW_ENTRY,
    live_fx::NOTED[0],
    live_fx::NOTED[1],
    live_fx::NOTED[2],
];

/// Places in [`Machine::near`].
const NEAR: usize = 4096;

/// The port of the function at `addr` when a call to it only runs the
/// port: nothing below looks at it by address. Almost every game call is
/// one of these, so they skip all of those checks at once.
#[inline]
fn plain(addr: u32) -> Option<GenFn> {
    /// A number per code word (0: not plain) and the port of each number.
    /// Two small tables: one of whole pointers is 8 bytes per code word,
    /// and every call to it missed the cache.
    struct Plain {
        number: Box<[u16]>,
        ports: Vec<Option<GenFn>>,
    }
    static T: OnceLock<Plain> = OnceLock::new();
    let t = T.get_or_init(|| {
        let mut v = vec![0; PORT_WORDS];
        let mut ports = vec![None];
        if std::env::var_os("SOR_CTRACE").is_some() {
            return Plain { number: v.into_boxed_slice(), ports };
        }
        for (i, f) in v.iter_mut().enumerate() {
            let a = i as u32 * 4;
            let checked = CHECKED.contains(&a)
                || pcsave::HOOKED.contains(&a)
                || pcboot::HOOKED.contains(&a)
                || native::OBSERVED.contains(&a)
                || mpeg::UNGUARDED.contains(&a)
                || platform::entry(a).is_some()
                || sor_native::hooks::lookup(a).is_some();
            if !checked && ports.len() <= u16::MAX as usize {
                if let Some(port) = ported(a) {
                    *f = ports.len() as u16;
                    ports.push(Some(port));
                }
            }
        }
        Plain { number: v.into_boxed_slice(), ports }
    });
    if addr % 4 != 0 {
        return None;
    }
    let n = *t.number.get(addr as usize / 4)?;
    t.ports[n as usize]
}

/// Ports written but not yet comparable on the oracle (`PENDING` lists).
/// The boot runs them and reports them as unverified.
fn pending() -> impl Iterator<Item = &'static sor_sim::gen::GenPort> {
    use sor_sim::ports::{leaf4, system};
    system::PENDING
        .iter()
        .chain(sor_sim::sdk::LIBRARY)
        .chain(leaf4::part2::PENDING)
        .chain(leaf4::dispatch::PENDING)
}

/// Name of a ported function, for logs.
pub fn port_name(addr: u32) -> Option<&'static str> {
    static N: OnceLock<HashMap<u32, &'static str>> = OnceLock::new();
    N.get_or_init(|| {
        let mut m = HashMap::new();
        for p in sor_sim::gen::REGISTRY.iter().chain(pending()) {
            m.entry(p.addr).or_insert(p.name);
        }
        m
    })
    .get(&addr)
    .copied()
}

/// A guest address with its name, for logs.
pub fn describe(addr: u32) -> String {
    if let Some(e) = platform::entry(addr) {
        format!("{addr:#x} {}", e.name)
    } else if let Some(n) = port_name(addr) {
        format!("{addr:#x} {n}")
    } else {
        format!("{addr:#x}")
    }
}

enum Msg {
    Run(Box<Machine>),
    Die,
}

/// What the host loop hears back.
enum HostMsg {
    /// Every guest thread waits: time must move.
    Idle(Box<Machine>),
    /// The running thread spins on memory only an interrupt can change
    /// (`while (flag == 0) {}`): the frame ends, and it resumes after the
    /// next VBlank's handlers.
    Spin(Box<Machine>),
    /// The game called `Exit`, or main returned.
    Exited(Box<Machine>, i32),
    /// A guest thread panicked.
    Crash(Option<Box<Machine>>, String),
    /// Not from a guest thread: something for the host loop's `waiting`
    /// call happened (a finished picture, see [`wake_host`]). Changes
    /// nothing in the game.
    Wake,
}

/// The host loop of the frame running with a `waiting` call
/// ([`Boot::frame_waiting`]), while it runs.
static WAKE: std::sync::Mutex<Option<Sender<HostMsg>>> = std::sync::Mutex::new(None);

/// Asks the host loop of a frame running with a `waiting` call to call it
/// now instead of at its next millisecond (the renderer: a picture is
/// ready to be shown). Nothing when no such frame runs. The guest threads
/// never see it: their scheduling and the game are unchanged.
pub fn wake_host() {
    if let Some(tx) = WAKE.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        let _ = tx.send(HostMsg::Wake);
    }
}

/// Unwinding payload that ends a host thread whose guest thread was
/// restarted (or whose run was replaced by a snapshot load).
struct Killed;

/// Keeps the panic hook quiet about [`Killed`] unwinds, which are how old
/// host threads end, not errors.
fn quiet_killed_threads() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let prev = panic::take_hook();
        panic::set_hook(Box::new(move |info| {
            if info.payload().downcast_ref::<Killed>().is_none() {
                prev(info);
            }
        }));
    });
}

struct Sched {
    /// The guest threads started so far: id and start generation.
    threads: Mutex<HashMap<i32, u32>>,
    /// The host thread that runs them all ([`fibers`]).
    guests: Sender<fibers::Order>,
    host: Sender<HostMsg>,
    status: StatusTable,
    /// Return 0 from unported calls instead of stopping.
    lenient: bool,
    /// Where each guest thread is parked (for snapshots), by thread id.
    parked: Mutex<HashMap<i32, snap::Parked>>,
}

/// Top of a guest thread's frame region (thread 0 is the host loop).
fn frame_top(tid: i32) -> u32 {
    let top = FRAMES_BASE + (tid as u32 + 1) * FRAME_REGION - 0x1_0000;
    assert!(top < FRAMES_END, "guest thread {tid}: no frame region left");
    top
}
const FRAME_BANDS: u32 = FRAME_REGION / 0x1_0000;

/// One host thread's view of the machine: the [`Guest`] ported code runs on.
struct Ctx<'t> {
    m: Option<Box<Machine>>,
    tid: i32,
    /// How a guest thread waits for its next turn (none on the host loop).
    turn: Option<&'t fibers::Turn>,
    sched: Arc<Sched>,
    /// Interrupt handlers running in this guest thread (or on the host loop).
    in_handler: u32,
    /// Loads since this thread last stored or called anything.
    quiet_reads: u32,
    /// Address of the previous load when it was a plain one (0 otherwise),
    /// to see the main loop's VSync wait (see [`SYS_VSYNC_FLAG`]).
    last_read: u32,
    /// Guest call stack: each call's function and its arguments (crash
    /// reports, hooks that ask who called, and snapshots, which rebuild a
    /// parked thread's calls with them).
    stack: Vec<(u32, snap::Args)>,
    /// Start generation of the guest thread this host thread runs.
    gen: u32,
    /// What this thread is doing when it next waits for its turn.
    park: snap::Park,
    /// While rebuilding from a snapshot: the chain and the next level.
    resume: Option<(Arc<snap::Parked>, usize)>,
    /// A thread started from a snapshot's chain that has not run yet: it
    /// is parked in that chain (a snapshot or rewind point taken before
    /// its first turn must keep it, not leave it out as not started).
    pending: Option<Arc<snap::Parked>>,
    /// A trial's notes while this runs one (see [`live`]).
    trial: Option<Box<live::Notes>>,
}

/// Loads with no store or call in between after which a thread counts as
/// spinning on an interrupt-set flag. Far above any real read-only loop
/// on the boot path; low enough to cost well under a millisecond.
const SPIN_READS: u32 = 200_000;

/// `classSYSTEM::m0` (the system object at 0x4ea140): the VBlank handler
/// sets it and `classSYSTEM::main_loop` waits on it with
/// `while (m0 == 0) {}`, nothing else reads it. Two loads of it in a row
/// with no store between mean that loop is spinning, and it would read
/// the same 0 until [`SPIN_READS`] parks it: parking at once gives the
/// same result without the ~200,000 loads (about a tenth of a gameplay
/// tick).
const SYS_VSYNC_FLAG: u32 = 0x004e_a140;

impl Ctx<'_> {
    fn backtrace(&self) -> String {
        let calls: Vec<_> = self.stack.iter().rev().take(40).map(|(a, _)| format!("    {}", describe(*a))).collect();
        calls.join("\n")
    }

    #[inline]
    fn m(&mut self) -> &mut Machine {
        self.m.as_mut().expect("machine held by the running guest thread")
    }

    /// Records where this thread is parked (for snapshots and rewind
    /// points). Must run BEFORE the machine leaves this thread: the host
    /// may save a rewind point the moment it has the machine back, and a
    /// late record left the previous chain in place (a rolled-back PC then
    /// resumed the main thread inside `classTASK::manager` while it really
    /// waited at the VSync spin, and ended a frame behind).
    fn register(&mut self) {
        if self.tid == 0 {
            return;
        }
        let mut parked = self.sched.parked.lock().expect("parked");
        // In place of the last one, in its memory (this runs at every pass).
        let p = parked.entry(self.tid).or_insert_with(|| snap::Parked { gen: self.gen, frames: Vec::new(), args: Vec::new(), park: self.park });
        p.gen = self.gen;
        p.frames.clear();
        p.args.clear();
        match &self.pending {
            Some(r) => {
                p.frames.extend_from_slice(&r.frames);
                p.args.extend_from_slice(&r.args);
                p.park = r.park;
            }
            None => {
                p.frames.extend(self.stack.iter().map(|c| c.0));
                p.args.extend(self.stack.iter().map(|c| c.1));
                p.park = self.park;
            }
        }
    }

    /// Blocks until this thread is given the machine again (call
    /// [`Self::register`] before giving it away).
    fn wait_turn(&mut self) {
        let turn = self.turn.expect("a guest thread waits");
        let msg = turn.suspend(());
        self.take_turn(msg);
    }

    /// A turn: the machine, or the end of this thread.
    fn take_turn(&mut self, msg: Msg) {
        match msg {
            Msg::Run(m) => self.m = Some(m),
            Msg::Die => {
                let mut p = self.sched.parked.lock().expect("parked");
                if p.get(&self.tid).is_some_and(|e| e.gen == self.gen) {
                    p.remove(&self.tid);
                }
                drop(p);
                panic::panic_any(Killed)
            }
        }
    }

    /// Hands the machine to guest thread `tid`, starting its fiber if
    /// this is a new start.
    fn send_to(&mut self, tid: i32) {
        let m = self.m.take().expect("machine held");
        hand_to(&self.sched, m, tid);
    }

    /// Runs queued interrupt handlers (VSync callbacks, alarms).
    fn run_handlers(&mut self) {
        while let Some(h) = self.m().plat.kernel.take_handler() {
            if std::env::var_os("SOR_KTRACE").is_some() {
                eprintln!("kt: t{} handler {}", self.tid, describe(h.addr));
            }
            self.m().plat.kernel.enter_interrupt();
            self.in_handler += 1;
            let args: Vec<u64> = h.args.iter().map(|&a| a as i32 as i64 as u64).collect();
            self.call(h.addr, &args, &[]);
            self.in_handler -= 1;
            self.m().plat.kernel.leave_interrupt();
        }
    }

    /// After a kernel call: runs handlers, then lets whichever thread the
    /// kernel picked run, and returns once this thread runs again.
    fn settle(&mut self) {
        if self.in_handler > 0 {
            return;
        }
        loop {
            self.run_handlers();
            let tid = self.tid;
            let k = &self.m().plat.kernel;
            if k.idle() {
                if std::env::var_os("SOR_KTRACE").is_some() {
                    eprintln!("kt: t{} idle", self.tid);
                }
                self.register();
                let m = self.m.take().expect("machine held");
                let _ = self.sched.host.send(HostMsg::Idle(m));
                self.wait_turn();
                continue;
            }
            let cur = k.running();
            let mine = cur == tid
                && k.thread(cur)
                    .is_some_and(|t| t.status == ThreadStatus::Running);
            if mine {
                return;
            }
            self.register();
            self.send_to(cur);
            self.wait_turn();
        }
    }

    fn check_exit(&mut self) {
        if let Some(Event::Exit(code)) = self.m().plat.event {
            let m = self.m.take().expect("machine held");
            let _ = self.sched.host.send(HostMsg::Exited(m, code));
            panic::panic_any(Killed);
        }
    }
}

/// Waits for the next message, spinning briefly first: the machine passes
/// between the host loop and the guest threads twice a frame or more, and
/// often comes back within microseconds, so a short spin saves the sleep/wake round trip through the
/// OS (slow to wake a parked core, notably on Windows). Same messages in
/// the same order as `recv`; only the waiting differs.
fn recv_soon<T>(rx: &Receiver<T>) -> Result<T, std::sync::mpsc::RecvError> {
    const SPIN: Duration = Duration::from_micros(30);
    let start = Instant::now();
    loop {
        for _ in 0..64 {
            match rx.try_recv() {
                Ok(v) => return Ok(v),
                Err(std::sync::mpsc::TryRecvError::Disconnected) => return Err(std::sync::mpsc::RecvError),
                Err(std::sync::mpsc::TryRecvError::Empty) => std::hint::spin_loop(),
            }
        }
        if start.elapsed() >= SPIN {
            return rx.recv();
        }
    }
}

/// As [`recv_soon`], calling `waiting` about every millisecond the wait
/// goes on (the guest threads run meanwhile). A message still wakes it at
/// once; it is taken late only by what a running `waiting` call takes.
/// A [`HostMsg::Wake`] calls `waiting` at once and is not returned.
fn recv_waiting(rx: &Receiver<HostMsg>, waiting: &mut dyn FnMut()) -> Result<HostMsg, std::sync::mpsc::RecvError> {
    use std::sync::mpsc::RecvTimeoutError;
    loop {
        match rx.recv_timeout(Duration::from_millis(1)) {
            Ok(HostMsg::Wake) => waiting(),
            Ok(v) => return Ok(v),
            Err(RecvTimeoutError::Disconnected) => return Err(std::sync::mpsc::RecvError),
            Err(RecvTimeoutError::Timeout) => waiting(),
        }
    }
}

/// Gives the machine to guest thread `tid` (its fiber started on demand).
fn hand_to(sched: &Arc<Sched>, m: Box<Machine>, tid: i32) {
    let t = m
        .plat
        .kernel
        .thread(tid)
        .expect("scheduled thread exists");
    let (gen, entry, arg) = (t.generation, t.param.entry, t.arg);
    let fresh = sched.threads.lock().expect("thread table").insert(tid, gen) != Some(gen);
    if fresh {
        let start = Start::Entry(entry, arg);
        let _ = sched.guests.send(fibers::Order::Start { sched: Arc::clone(sched), tid, gen, start });
    }
    let _ = sched.guests.send(fibers::Order::Run(m, tid));
}

/// How a guest thread's fiber begins.
pub(crate) enum Start {
    /// At the thread's entry (`main` for the main thread).
    Entry(u32, u32),
    /// Rebuilt from a snapshot where it was parked.
    Resume(Arc<snap::Parked>),
}

/// Body of a guest thread's fiber, from its first turn (`first`).
fn guest_thread(sched: Arc<Sched>, tid: i32, gen: u32, turn: &fibers::Turn, first: Msg, start: Start) {
    sor_sim::rt::set_frame_region(frame_top(tid), FRAME_BANDS);
    sor_sim::rt::set_loop_budget(u64::MAX);
    let mut ctx = Ctx {
        m: None,
        tid,
        turn: Some(turn),
        sched: Arc::clone(&sched),
        in_handler: 0,
        quiet_reads: 0,
        last_read: 0,
        stack: Vec::new(),
        gen,
        park: snap::Park::Fresh,
        resume: None,
        pending: match &start {
            // SOR_PENDING_CHAIN=0: the old way (left out until it ran).
            Start::Resume(_) if std::env::var("SOR_PENDING_CHAIN").as_deref() == Ok("0") => None,
            Start::Resume(p) => Some(Arc::clone(p)),
            Start::Entry(..) => None,
        },
        trial: None,
    };
    let r = panic::catch_unwind(AssertUnwindSafe(|| {
        ctx.take_turn(first);
        ctx.park = snap::Park::Other;
        let (entry, arg) = match start {
            Start::Entry(entry, arg) => (entry, arg),
            Start::Resume(p) => {
                // Parked in `settle` (a kernel call or a spin wait): what
                // follows the wait there is another `settle`.
                ctx.settle();
                // From here the live call stack is the chain being rebuilt.
                ctx.pending = None;
                ctx.resume = Some((p, 0));
                ctx.resume_level();
                ctx.resume = None;
                (u32::MAX, 0)
            }
        };
        if tid == MAIN_THREAD {
            if entry != u32::MAX {
                // crt0: the ELF is loaded and bss is zero; `_InitSys`-style
                // kernel setup has no counterpart in the model.
                let argc = ctx.m().ram.read_n::<4>(ARGC_ADDR);
                let argc = u32::from_le_bytes(argc);
                ctx.call(MAIN, &[argc as i32 as i64 as u64, u64::from(ARGC_ADDR + 4)], &[]);
            }
            let m = ctx.m.take().expect("machine held");
            let _ = sched.host.send(HostMsg::Exited(m, 0));
            return;
        }
        if entry != u32::MAX {
            ctx.call(entry, &[u64::from(arg)], &[]);
        }
        // Returning from the entry is ExitThread.
        ctx.m().plat.kernel.exit_thread();
        ctx.run_handlers();
        let m = ctx.m.take().expect("machine held");
        if m.plat.kernel.idle() {
            let _ = sched.host.send(HostMsg::Idle(m));
        } else {
            let cur = m.plat.kernel.running();
            hand_to(&sched, m, cur);
        }
    }));
    if let Err(p) = r {
        if p.downcast_ref::<Killed>().is_some() {
            return;
        }
        let msg = p
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string()))
            .unwrap_or_else(|| "panic".into());
        let msg = format!("guest thread {tid}: {msg}\nguest call stack:\n{}", ctx.backtrace());
        let _ = sched.host.send(HostMsg::Crash(ctx.m.take(), msg));
    }
}

impl Ctx<'_> {
    /// Snapshot resume: runs level `n` of the parked chain (see
    /// [`sor_sim::resume`]) and returns what its parked call returned.
    fn resume_level(&mut self) -> (u64, Ps2F32) {
        let (p, n) = self.resume.clone().expect("resuming");
        let addr = p.frames[n];
        let a = p.args[n];
        let int = &a.int[..a.n_int as usize];
        let float: Vec<Ps2F32> = a.float[..a.n_float as usize].iter().map(|&b| Ps2F32::from_bits(b)).collect();
        self.stack.push((addr, a));
        let last = n + 1 == p.frames.len();
        let r = match (last, p.park) {
            // The innermost frame is the kernel call itself: it already
            // ran, and returns what it returned then.
            (true, snap::Park::Kernel(v)) => (v, Ps2F32::ZERO),
            _ => {
                let callee = if last { sor_sim::resume::SPIN } else { p.frames[n + 1] };
                let run = sor_sim::resume::lookup(addr, callee).expect("resumable chain");
                self.resume = Some((Arc::clone(&p), n + 1));
                run(self, int, &float)
            }
        };
        self.stack.pop();
        r
    }
}

/// Four quadwords out of their bytes.
#[inline(always)]
fn quads(b: &[u8; 64]) -> [u128; 4] {
    let mut out = [0; 4];
    for (q, b) in out.iter_mut().zip(b.chunks_exact(16)) {
        *q = u128::from_le_bytes(b.try_into().unwrap());
    }
    out
}

impl Guest for Ctx<'_> {
    fn resume_next(&mut self) -> (u64, Ps2F32) {
        self.resume_level()
    }
    fn read_u8(&mut self, addr: u32) -> u8 {
        self.read_u64_any(addr, 1) as u8
    }
    fn read_u16(&mut self, addr: u32) -> u16 {
        self.read_u64_any(addr, 2) as u16
    }
    fn read_u32(&mut self, addr: u32) -> u32 {
        self.read_u64_any(addr, 4) as u32
    }
    fn read_u64(&mut self, addr: u32) -> u64 {
        self.read_u64_any(addr, 8)
    }
    fn read_u128(&mut self, addr: u32) -> u128 {
        self.note_read();
        if addr as usize + 16 <= mem::RAM_SIZE {
            let a = addr as usize;
            return u128::from_le_bytes(self.m().ram.main[a..a + 16].try_into().unwrap());
        }
        if let Some(b) = self.m().ram.frame_read::<16>(addr) {
            return u128::from_le_bytes(b);
        }
        if let Region::Hw(a) = classify(addr) {
            let m = self.m();
            let lo = m.plat.hw_read(a) as u128;
            let hi = m.plat.hw_read(a + 8) as u128;
            return lo | hi << 64;
        }
        u128::from_le_bytes(self.m().ram.read_n::<16>(addr))
    }
    fn write_u8(&mut self, addr: u32, v: u8) {
        self.write_any(addr, 1, v as u64)
    }
    fn write_u16(&mut self, addr: u32, v: u16) {
        self.write_any(addr, 2, v as u64)
    }
    fn write_u32(&mut self, addr: u32, v: u32) {
        self.write_any(addr, 4, v as u64)
    }
    fn write_u64(&mut self, addr: u32, v: u64) {
        self.write_any(addr, 8, v)
    }
    fn write_u128(&mut self, addr: u32, v: u128) {
        // As for the smaller stores: main RAM with no tool watching first.
        let m = self.m.as_mut().expect("machine held by the running guest thread");
        if m.writers.is_none() && m.ram.plain_write(addr, &v.to_le_bytes()) {
            self.quiet_reads = 0;
            if let Some(c) = m.native.as_mut() {
                c.record(addr, 16);
            }
            return;
        }
        self.write_u128_slow(addr, v)
    }

    fn read_qw4(&mut self, addr: u32) -> [u128; 4] {
        // Close to the spin limit the count must stop on the exact load.
        if self.quiet_reads + 4 < SPIN_READS {
            if let Some(b) = self.m().ram.plain_read::<64>(addr) {
                self.quiet_reads += 4;
                self.last_read = 0;
                return quads(&b);
            }
        }
        [0, 16, 32, 48].map(|o| self.read_u128(addr.wrapping_add(o)))
    }

    fn write_qw4(&mut self, addr: u32, v: [u128; 4]) {
        let m = self.m.as_mut().expect("machine held by the running guest thread");
        if m.writers.is_none() {
            let mut b = [0u8; 64];
            for (to, q) in b.chunks_exact_mut(16).zip(v) {
                to.copy_from_slice(&q.to_le_bytes());
            }
            if m.ram.plain_write(addr, &b) {
                self.quiet_reads = 0;
                if let Some(c) = m.native.as_mut() {
                    // As in `write_words`.
                    c.record(addr, 16);
                    c.record(addr + 16, 48);
                }
                return;
            }
        }
        for (i, q) in v.into_iter().enumerate() {
            self.write_u128(addr.wrapping_add(16 * i as u32), q);
        }
    }

    fn read_qw4_for(&mut self, dst: u32, src: u32) -> Option<[u128; 4]> {
        // Loading and storing in turn counts one load at most before the
        // next store clears the count. A store must not reach a quadword
        // that is still to be loaded: the same place is fine (each result
        // goes where its own quadword was), and so is no overlap at all.
        let same = dst == src;
        let apart = dst.abs_diff(src) >= 64;
        if !(same || apart) || self.quiet_reads + 1 >= SPIN_READS {
            return None;
        }
        let ram = &self.m().ram;
        // Both under their plain addresses, so no other name for a place.
        if !ram.is_plain(dst, 64) {
            return None;
        }
        let b = ram.plain_read::<64>(src)?;
        self.last_read = 0;
        Some(quads(&b))
    }

    fn write_words(&mut self, addr: u32, bytes: &[u8]) {
        let n = bytes.len() as u32;
        // Tools that note each store, and anything not in the frame
        // regions, go word by word.
        if n % 4 != 0 || n == 0 || self.m().writers.is_some() || !mem::in_frames(addr, n) {
            for (i, w) in bytes.chunks_exact(4).enumerate() {
                self.write_u32(addr.wrapping_add(4 * i as u32), u32::from_le_bytes([w[0], w[1], w[2], w[3]]));
            }
            return;
        }
        self.quiet_reads = 0;
        let m = self.m();
        if let Some(c) = m.native.as_mut() {
            // As the words one after the other: the first may join the
            // last range, the rest extend it.
            c.record(addr, 4);
            if n > 4 {
                c.record(addr + 4, n - 4);
            }
        }
        m.ram.frame_write_all(addr, bytes);
    }
    fn read_words(&mut self, addr: u32, out: &mut [u8]) {
        let n = out.len() as u32;
        // Close to the spin limit the count must stop on the exact load.
        if n % 4 != 0 || n == 0 || self.quiet_reads + n / 4 >= SPIN_READS || !mem::in_frames(addr, n) {
            for (i, w) in out.chunks_exact_mut(4).enumerate() {
                w.copy_from_slice(&self.read_u32(addr.wrapping_add(4 * i as u32)).to_le_bytes());
            }
            return;
        }
        self.quiet_reads += n / 4;
        self.last_read = addr + n - 4;
        self.m().ram.frame_read_all(addr, out);
    }

    fn call(&mut self, addr: u32, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
        if self
            .m
            .as_ref()
            .and_then(|m| m.hooks.as_ref())
            .is_some_and(|h| h.wants(addr))
        {
            return self.call_hooked(addr, int, float);
        }
        self.call_unhooked(addr, int, float)
    }
}

impl hooks::HookHost for Ctx<'_> {
    fn take_machine(&mut self) -> Box<Machine> {
        self.m.take().expect("machine held by the running guest thread")
    }
    fn put_machine(&mut self, m: Box<Machine>) {
        self.m = Some(m);
    }
}

impl Ctx<'_> {
    /// A call to a hooked address: the hooks' `before`, the call (unless a
    /// hook answered it), then their `after` (see [`hooks`]).
    fn call_hooked(&mut self, addr: u32, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
        let caller = self.stack.last().map_or(0, |f| f.0);
        let mut c = hooks::Call {
            addr,
            caller,
            int: int.to_vec(),
            float: float.to_vec(),
            ret: None,
        };
        self.run_hooks(|h, cx| h.before(cx, &mut c));
        let r = match c.ret.take() {
            Some(r) => r,
            None => self.call_unhooked(addr, &c.int, &c.float),
        };
        c.ret = Some(r);
        self.run_hooks(|h, cx| h.after(cx, &mut c));
        c.ret.unwrap_or(r)
    }

    /// Runs `f` with the hooks out of the machine. A trial may be given up
    /// inside one (see [`live`]): the hooks go back first then, as the game
    /// plays on with them.
    #[inline]
    fn run_hooks(&mut self, f: impl FnOnce(&mut hooks::Hooks, &mut hooks::HookCx<'_>)) {
        let Some(mut h) = self.m().hooks.take() else { return };
        if self.trial.is_none() {
            f(&mut h, &mut hooks::HookCx::new(self));
            self.m().hooks = Some(h);
            return;
        }
        let r = panic::catch_unwind(AssertUnwindSafe(|| f(&mut h, &mut hooks::HookCx::new(self))));
        self.m().hooks = Some(h);
        if let Err(e) = r {
            panic::resume_unwind(e);
        }
    }

    /// Every game call goes through here (after the hooks, if any).
    #[inline]
    fn call_unhooked(&mut self, addr: u32, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
        if addr == live_fx::PROJECT {
            self.note_point(int);
        }
        if self.trial.is_some() {
            return self.call_trial(addr, int, float);
        }
        self.quiet_reads = 0;
        let slot = &mut self.m().near[(addr >> 3 ^ addr >> 15) as usize % NEAR];
        if slot.0 != addr {
            *slot = (addr, plain(addr));
        }
        if let Some(f) = slot.1 {
            let m = self.m();
            if m.report.has_seen(addr) && !m.menu.watch.contains(&addr) {
                m.report.calls += 1;
                let recording = m.native.as_ref().is_some_and(|c| c.recording());
                self.stack.push((addr, snap::Args::new(int, float)));
                let r = f(self, int, float);
                if recording {
                    // What `native_end` does for a call inside a hooked one.
                    self.m().plat.hw.drop_dma_writes();
                    self.native_elide();
                }
                self.stack.pop();
                return r;
            }
        }
        self.call_checked(addr, int, float)
    }

    /// A call with everything the runtime does around some functions (see
    /// [`plain`]).
    fn call_checked(&mut self, addr: u32, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
        {
            static CT: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
            if *CT.get_or_init(|| std::env::var_os("SOR_CTRACE").is_some()) && self.tid == 1 {
                let depth = self.stack.len();
                if depth <= 3 {
                    eprintln!("ct: d{depth} {}", describe(addr));
                }
            }
        }
        let arg0 = int.first().copied().unwrap_or(0) as u32;
        if addr == movie_wait::NO_DATA {
            self.m().movie_wait = Default::default();
        } else if addr == movie_wait::WAIT_SEMA {
            self.movie_wait();
        }
        if addr == live::TASK_MOVE_MAIN {
            let (tid, real) = (self.tid, self.trial.is_none());
            let m = self.m();
            m.live_task = Some((arg0, m.frame_no));
            if real {
                m.live_stack = (tid, sor_sim::rt::depth());
            }
        }
        if self.trial.is_none() && live_fx::NOTED.contains(&addr) && self.m().live_fx.is_some() {
            self.note_fx(addr, int);
        }
        if addr == live::DRAW_ENTRY && self.m().live_drawn.is_some() {
            if let Some(j) = live_pose::model(self, arg0) {
                if let Some(d) = self.m().live_drawn.as_mut() {
                    d.insert(arg0, j);
                }
            }
        }
        self.stack.push((addr, snap::Args::new(int, float)));
        {
            let menu = &mut self.m().menu;
            if menu.watch.contains(&addr) {
                menu.calls.push((addr, arg0));
            }
        }
        let skip = if addr == EV_SCHEDULER_MAIN && self.m().skip_event {
            self.force_skip(arg0)
        } else {
            None
        };
        if addr == MOVIE_GET_FRAME {
            self.m().movie_quiet = 0;
        }
        if addr == MOVIE_GET_FRAME && self.m().skip_event {
            self.force_movie_skip();
        }
        // Crowd meter under the lock-on / crouch toggles: the latched
        // buttons out of the idle check.
        let latched = self.m().crowd_latched;
        if addr == AUDIENCE_MOVE {
            // Host only: the controller speaker's crowd route.
            sor_audio::mix::crowd_seen();
        }
        let crowd_on = if addr == AUDIENCE_MOVE && latched != 0 {
            let on = self.read_u32(PAD_ON);
            if on & latched != 0 {
                self.write_u32(PAD_ON, on & !latched);
                Some(on)
            } else {
                None
            }
        } else {
            None
        };
        // Orbit camera: (mDist, mType) to put back after a type-1 set.
        let mut set_restore = None;
        let mut set_int = Vec::new();
        let mut lock_after = None;
        if addr == CAM_SET {
            let caller = self.stack.iter().rev().nth(1).map_or(0, |f| f.0);
            let ty = int.get(1).map(|&t| t as u16).unwrap_or(u16::MAX);
            let ours = (caller == CAM_CTRL_MOVE && ty == 0) || (caller == CAM_FREE_MOVE && ty == 1);
            if ours && self.m().lock_watch {
                lock_after = Some(());
            }
            if ours {
                if self.m().orbit.is_none() {
                    self.m().orbit_state = None;
                } else if self.orbit_apply(arg0, ty) && ty == 1 {
                    set_restore = Some((
                        self.read_u32(arg0.wrapping_add(0x38)),
                        self.read_u16(arg0.wrapping_add(0x26)),
                    ));
                    set_int = int.to_vec();
                    set_int[1] = 0;
                }
            }
        }
        let call_int = if set_restore.is_some() { &set_int[..] } else { int };
        let hooked = self.native_begin(addr, int);
        let mut r = self.call_inner(addr, call_int, float);
        // Not in a trial: the list kept for the game would be one it has not
        // loaded, and a machine beside it has no wording set.
        if addr == pctext::SET_DATA && self.trial.is_none() {
            let id = int.get(3).copied().unwrap_or(0) as u32;
            pcterms::after_set_data(self.m(), arg0, id);
        }
        if addr == pctext::SET_DATA && self.m().pc_text {
            let id = int.get(3).copied().unwrap_or(0) as u32;
            let n = pctext::after_set_data(self, arg0, id);
            if n > 0 {
                self.m().log.push(format!("[saves] {n} memory-card messages now speak of the save folder\n"));
            }
        }
        if hooked {
            self.native_end(addr);
        }
        if let Some((dist, ty)) = set_restore {
            self.write_u32(arg0.wrapping_add(0x38), dist);
            self.write_u16(arg0.wrapping_add(0x26), ty);
        }
        if lock_after.is_some() {
            self.lock_record();
        }
        if let Some(saved) = skip {
            self.unforce_skip(arg0, saved);
        }
        if let Some(on) = crowd_on {
            self.write_u32(PAD_ON, on);
        }
        if addr == MOVIE_TASK_MOVE {
            if let Some((word, bit)) = self.m().movie_forced.take() {
                let v = self.read_u32(word);
                self.write_u32(word, v & !bit);
            }
        }
        if addr == MENU_INPUT {
            r.0 = self.menu_probe(int, r.0);
        }
        if addr == PAD_ANALOG_GET && self.m().cam_mouse.is_some() {
            self.mouse_look(int);
        }
        self.stack.pop();
        r
    }
}

impl Ctx<'_> {
    /// Native renderer: before a call. True when a capture is running, so
    /// [`Ctx::native_end`] must see the return.
    fn native_begin(&mut self, addr: u32, int: &[u64]) -> bool {
        if addr == native::FRAME_TO_STENCIL && self.m().native.is_some() {
            let quiet = self.quiet_reads;
            native::note_frame_copy(self, int);
            self.quiet_reads = quiet;
        }
        let Some(c) = self.m().native.as_mut() else { return false };
        let was = c.recording();
        c.observe(addr, int);
        match c.wants_any(addr) {
            Some((hook, native::Build::Pre(build))) => {
                // Builders only read; their reads must not count towards the
                // game's spin detection (that would change its timing).
                let quiet = self.quiet_reads;
                let item = match self.movie_from_decoder(addr, int) {
                    Some(item) => Some(item),
                    None if slow_parts::on() => {
                        let t = std::time::Instant::now();
                        let item = build(self, int);
                        slow_parts::add(hook.system.name(), t.elapsed());
                        item
                    }
                    None => build(self, int),
                };
                self.quiet_reads = quiet;
                let m = self.m();
                m.plat.hw.take_dma_writes();
                if let Some(c) = m.native.as_mut() {
                    c.begin(hook, item);
                }
                true
            }
            Some((hook, native::Build::Post(post))) => {
                let quiet = self.quiet_reads;
                let peek = native::pre_peek(self, addr, int.get(1).copied().unwrap_or(0) as u32);
                self.quiet_reads = quiet;
                let m = self.m();
                m.plat.hw.take_dma_writes();
                if let Some(c) = m.native.as_mut() {
                    match peek {
                        Some(v) => c.begin_post(hook, post, &[int, &[v]].concat()),
                        None => c.begin_post(hook, post, int),
                    }
                }
                true
            }
            None => was,
        }
    }

    /// `Cms_MovieSetImage`: the field it uploads, straight from the
    /// decoder's picture (no macroblocks read back), when the decoder
    /// still holds it.
    fn movie_from_decoder(&mut self, addr: u32, int: &[u64]) -> Option<sor_native::Item> {
        if addr != native::MOVIE_SET_IMAGE || !self.m().pc_movies {
            return None;
        }
        let image = *int.get(1)? as u32;
        let pic = self.m().plat.mpeg.shown(image)?.clone();
        native::movie_item(&pic, image)
    }

    fn native_end(&mut self, addr: u32) {
        let m = self.m();
        let dma = m.plat.hw.take_dma_writes();
        let Some(c) = m.native.as_mut() else { return };
        let Some((post, args)) = c.post_due(addr) else {
            c.end(addr, dma);
            self.native_elide();
            return;
        };
        // Built after the call: its reads see what the call left. They do
        // not count towards spin detection (see `native_begin`).
        let seen = c.seen.clone();
        let system = c.active_system();
        let t_built = slow_parts::on().then(std::time::Instant::now);
        let quiet = self.quiet_reads;
        let built = post(self, &args, &seen);
        let need = match (built.as_ref(), self.m().native.as_mut()) {
            (Some(b), Some(c)) => c.unsent(&b.meshes),
            _ => Vec::new(),
        };
        if let Some(c) = self.m().native.as_mut() {
            c.trace_built(addr, &args, built.as_ref(), need.len());
        }
        let uploads: Vec<_> = need.iter().map(|s| (s.key, native::load_mesh(self, s))).collect();
        if let (Some(t), Some(sys)) = (t_built, system) {
            slow_parts::add(sys.name(), t.elapsed());
        }
        let area = self.read_u16(ORBIT_AREA_NO);
        self.quiet_reads = quiet;
        let m = self.m();
        if let Some(c) = m.native.as_mut() {
            c.end_built(addr, dma, built, uploads, area);
            c.cloth_ahead(&m.ram);
        }
        self.native_elide();
    }

    /// Hands the native items' skipped vertex lines to the DMA capture.
    fn native_elide(&mut self) {
        let m = self.m();
        if let Some(c) = m.native.as_mut() {
            c.send_elide(&mut m.plat.hw.elide);
        }
        // The area's per-frame texture re-sends, once levels and
        // characters read their textures from the table (not GS memory).
        if let Some(t) = vram_tex::take_reload_tags() {
            let native = m.native.as_ref().is_some_and(|c| c.textures_native());
            m.plat.hw.elide.set_direct(if native { t } else { Vec::new() });
        }
    }

    /// The PC orbit camera, run just before the game's camera builds its
    /// view (see [`CAM_SET`]). It hands back to the game's camera (and
    /// starts again from wherever that leaves the view) during in-engine
    /// cutscenes. `ty` is the `set` type the game asked for: 0 (from
    /// `mPos` to `mTgt`) or 1 (`free_move`: from angles and `mDist`).
    /// True when the orbit placed the camera.
    ///
    /// How it moves, as in PC third-person action games:
    /// - the mouse turns it 1:1 (no smoothing here; the host smooths only
    ///   the stick);
    /// - it frames slightly ahead of where the player is running, and
    ///   follows the player's height more softly than their ground
    ///   position, so steps and attack hops do not shake the view;
    /// - it never tilts below the player's feet (the floor would block it);
    /// - walls pull it in quickly and it eases back out (three rays, so
    ///   brushing past a corner does not pop);
    /// - while the lock-on is held it swings round behind the player to
    ///   face the target, and backs off to keep both in view.
    fn orbit_apply(&mut self, cam: u32, ty: u16) -> bool {
        use std::f32::consts::{PI, TAU};
        let input = self.m().orbit.map(|o| {
            let inv = self.read_u8(CAM_INVERT);
            let sx = if inv & 1 != 0 { -o.stick_yaw } else { o.stick_yaw };
            let sy = if inv & 2 != 0 { -o.stick_pitch } else { o.stick_pitch };
            (o.yaw + sx, o.pitch + sy)
        });
        if let Some(o) = self.m().orbit.as_mut() {
            *o = OrbitIn::default();
        }
        let Some((yaw_in, pitch_in)) = input else { return false };
        let hand_back = |c: &mut Ctx, why: &str| {
            c.m().cam_ticks = [None; 2];
            if c.m().orbit_state.take().is_some() {
                println!("reforged: orbit camera hands back ({why})");
            }
            false
        };
        if self.read_u32(SYS_FLAGS) & 0x4000_0000 != 0 {
            return hand_back(self, "cutscene");
        }
        let pl = self.call(GET_PLAYER, &[PLAYER_LIST as u64, 0, 0], &[]).0 as u32;
        if pl == 0 {
            return hand_back(self, "no player");
        }
        // The game's own first-person views: R2 for Agrippa
        // (`classPLAYER::fps_ctrl` 0x14a530), Octavianus aiming a throw
        // (`Pl_move_throw` 0x161cb0) and peeping through a hole (pl10
        // `move_peep`). They set camera flag 4 (0x5233a4; the eye point
        // goes to 0x5232a0) and/or the conditions with which
        // `Pl_parts_disp_control` 0x158f90 hides the player's model. The
        // game's camera shows them; the orbit keeps its angle for after.
        let cond = self.read_u64(pl.wrapping_add(PL_CONDITION));
        let aside = self.read_u32(PL_CAM_FLAG) & 4 != 0 || cond & PL_HIDDEN_VIEW != 0;
        if std::mem::replace(&mut self.m().orbit_aside, aside) != aside {
            println!("reforged: orbit camera {}", if aside { "steps aside (first-person view)" } else { "back" });
        }
        if aside {
            self.m().cam_ticks = [None; 2];
            return false;
        }
        let vec3 = |c: &mut Ctx, a: u32| {
            [0u32, 4, 8].map(|o| f32::from_bits(c.read_u32(a.wrapping_add(o))))
        };
        let pos = vec3(self, cam);
        let des = vec3(self, cam.wrapping_add(0x10));
        let plp = vec3(self, pl.wrapping_add(PL_POS));
        let v = [des[0] - pos[0], des[1] - pos[1], des[2] - pos[2]];
        let vd = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        // The distance the game wants: `free_move` keeps it in `mDist`.
        let d = if ty == 1 { f32::from_bits(self.read_u32(cam.wrapping_add(0x38))) } else { vd };
        if !(d > 1.0) || !d.is_finite() || !(vd > 1.0) || plp.iter().any(|x| !x.is_finite()) {
            return hand_back(self, "no view");
        }
        // Lock-on framing: only while the lock-on button is held (or
        // latched by the toggle option) and the game has a target.
        let target = self.read_u32(pl.wrapping_add(PL_LOCKON));
        let held = self.read_u32(pl.wrapping_add(PL_PAD_ON)) & PAD_LOCKON != 0;
        let tpos = if target != 0 && held {
            Some(vec3(self, target.wrapping_add(PL_POS))).filter(|t| t.iter().all(|x| x.is_finite()))
        } else {
            None
        };
        let lift_now = (des[1] - plp[1]).clamp(60.0, 260.0);
        let area = self.read_u16(ORBIT_AREA_NO);
        if let Some(st) = self.m().orbit_state {
            let jump = ((plp[0] - st.prev[0]).powi(2) + (plp[1] - st.prev[1]).powi(2) + (plp[2] - st.prev[2]).powi(2)).sqrt();
            if st.pl != pl || st.area != area || !(jump < ORBIT_TELEPORT) {
                self.m().orbit_state = None;
                self.m().cam_ticks = [None; 2];
                println!("reforged: orbit camera starts again (new area or player)");
            }
        }
        if self.m().orbit_state.is_none() {
            println!("reforged: orbit camera on ({})", if ty == 1 { "free camera" } else { "stage camera" });
        }
        let st = self.m().orbit_state.get_or_insert(OrbitState {
            // pos = tgt - dist * (sin y cos x, sin x, cos y cos x), as the
            // game's own camera types place it.
            yaw: v[0].atan2(v[2]),
            pitch: (v[1] / vd).clamp(-1.0, 1.0).asin(),
            dist: d,
            tgt: [plp[0], plp[1] + lift_now, plp[2]],
            lift: lift_now,
            reach: d,
            prev: plp,
            lead: [0.0; 2],
            extra: 0.0,
            pl,
            area,
            fp_pitch: 0.0,
        });
        let wrap = |a: f32| {
            let a = (a + PI).rem_euclid(TAU) - PI;
            if a.is_finite() { a } else { 0.0 }
        };
        // Player speed on the ground this frame; a jump of more than a
        // stride is a teleport, not running.
        let mut vel = [plp[0] - st.prev[0], plp[2] - st.prev[2]];
        st.prev = plp;
        if vel[0].hypot(vel[1]) > 60.0 {
            vel = [0.0, 0.0];
        }
        let mut focus = [plp[0], plp[2]];
        let mut extra = 0.0;
        if let Some(t) = tpos {
            let dx = [t[0] - plp[0], t[2] - plp[2]];
            let sep = dx[0].hypot(dx[1]);
            if sep > 1.0 {
                st.yaw = wrap(st.yaw + wrap(dx[0].atan2(dx[1]) - st.yaw) * 0.12);
                let k = (0.3f32).min(150.0 / sep);
                focus = [plp[0] + dx[0] * k, plp[2] + dx[1] * k];
                extra = (sep * 0.35).min(200.0);
            }
            st.lead = [0.0, 0.0];
        } else {
            // Turning right lowers the yaw angle.
            st.yaw = wrap(st.yaw - yaw_in);
            let lead = [vel[0] * 9.0, vel[1] * 9.0];
            let len = lead[0].hypot(lead[1]);
            let k = if len > 70.0 { 70.0 / len } else { 1.0 };
            st.lead[0] += (lead[0] * k - st.lead[0]) * 0.06;
            st.lead[1] += (lead[1] * k - st.lead[1]) * 0.06;
            focus = [plp[0] + st.lead[0], plp[2] + st.lead[1]];
        }
        // Distance and height follow the game's own choice, slowly.
        st.dist += (d - st.dist) * 0.02;
        st.lift += (lift_now - st.lift) * 0.03;
        st.extra += (extra - st.extra) * 0.08;
        let dist = st.dist + st.extra;
        // Pitch: the mouse or stick turns it; it is held between looking
        // well down onto the player and level with their feet from below.
        let floor = ((st.lift - 25.0) / dist).clamp(-1.0, 1.0).asin().min(ORBIT_PITCH_UP);
        if pitch_in > 0.0 {
            st.pitch = (st.pitch + pitch_in).min(floor.max(st.pitch));
        } else if pitch_in < 0.0 {
            st.pitch = (st.pitch + pitch_in).max(ORBIT_PITCH_DOWN.min(st.pitch));
        }
        if st.pitch > floor {
            st.pitch += (floor - st.pitch) * 0.25;
        }
        // Ground position is followed closely, height softly.
        let goal = [focus[0], plp[1] + st.lift, focus[1]];
        st.tgt[0] += (goal[0] - st.tgt[0]) * 0.32;
        st.tgt[2] += (goal[2] - st.tgt[2]) * 0.32;
        st.tgt[1] += (goal[1] - st.tgt[1]) * 0.12;
        let (sy, cy) = st.yaw.sin_cos();
        let (sx, cx) = st.pitch.sin_cos();
        let mut t = st.tgt;
        let reach = st.reach;
        let back = [sy * cx, sx, cy * cx];
        let side = [cy * 18.0, 0.0, -sy * 18.0];
        // The target runs ahead of the player and trails a sudden stop, so
        // next to a wall it can sit against or behind it. It comes back
        // towards the player until the camera has room on this side.
        let keep_in = orbit_wall_keep();
        if keep_in {
            t = self.orbit_target_inside(pl, t, [plp[0], t[1], plp[2]], back, dist);
        }
        let at = |r: f32, s: f32| {
            [
                t[0] - r * back[0] + s * side[0],
                t[1] - r * back[1],
                t[2] - r * back[2] + s * side[2],
            ]
        };
        // Walls: the nearest of three rays (centre and either side) sets
        // how far out the camera may go.
        let mut wall: Option<f32> = None;
        // The nearest wall itself: the camera is never put past it.
        let mut hard = f32::INFINITY;
        for s in [0.0f32, -1.0, 1.0] {
            let from = [t[0] + s * side[0], t[1], t[2] + s * side[2]];
            if let Some(h) = self.orbit_obstruct(pl, at(dist, s), from) {
                let dh = ((h[0] - from[0]).powi(2) + (h[1] - from[1]).powi(2) + (h[2] - from[2]).powi(2)).sqrt();
                let w = (dh - ORBIT_WALL_GAP).max(ORBIT_MIN_REACH).min(dist);
                if keep_in {
                    hard = hard.min((dh - ORBIT_WALL_SKIN).max(1.0));
                }
                wall = Some(wall.map_or(w, |o: f32| o.min(w)));
            }
        }
        let limit = wall.unwrap_or(dist).min(hard);
        let reach = if limit < reach {
            // In quickly, and never more than a little behind the wall.
            (reach + (limit - reach) * 0.6).min(limit + 8.0)
        } else {
            reach + (limit - reach) * 0.07
        };
        let mut reach = reach.min(hard);
        // The game's walls are simpler than the ones drawn: out of thin
        // posts and corners, too.
        if !self.m().camera_shared && orbit_drawn_walls() {
            if let Some(c) = &self.m().native {
                reach = c.walls.reach(area, t, back.map(|v| -v), side, reach, ORBIT_MIN_REACH.min(reach));
            }
        }
        let st = self.m().orbit_state.as_mut().expect("orbit state");
        st.reach = reach;
        let mut p = at(reach, 0.0);
        let mut t = t;
        if self.m().first_person {
            let st = self.m().orbit_state.as_mut().expect("orbit state");
            st.fp_pitch = (st.fp_pitch + pitch_in).clamp(-FP_PITCH_LIMIT, FP_PITCH_LIMIT);
            let (fs, fc) = st.fp_pitch.sin_cos();
            let look = [sy * fc, fs, cy * fc];
            if let Some((e, d)) = self.fp_eye(pl, look) {
                p = e;
                t = [e[0] + d[0] * 100.0, e[1] + d[1] * 100.0, e[2] + d[2] * 100.0];
            }
        }
        if let Some(aside) = self.m().look_aside {
            (p, t) = *self.m().look_from.get_or_insert((p, t));
            let (s, c) = aside.sin_cos();
            let v = [t[0] - p[0], t[2] - p[2]];
            t = [p[0] + v[0] * c + v[1] * s, t[1], p[2] - v[0] * s + v[1] * c];
        }
        let fov_y = f32::from_bits(self.read_u32(cam.wrapping_add(0x3c)));
        let m = self.m();
        m.cam_tick_no += 1;
        let now = CameraTick { tick: m.cam_tick_no, pos: p, target: t, up: [0.0, 1.0, 0.0], fov_y };
        m.cam_ticks = [m.cam_ticks[1], Some(now)];
        for i in 0..3u32 {
            self.write_u32(cam.wrapping_add(4 * i), p[i as usize].to_bits());
            self.write_u32(cam.wrapping_add(0x10 + 4 * i), t[i as usize].to_bits());
        }
        true
    }

    /// The orbit target `t` moved towards the player (`own`, the point over
    /// them at the same height) as far as the walls need: never through a
    /// wall, and with room behind it for the camera, which looks along
    /// `back` from up to `dist` away.
    fn orbit_target_inside(&mut self, pl: u32, t: [f32; 3], own: [f32; 3], back: [f32; 3], dist: f32) -> [f32; 3] {
        let mix = |a: [f32; 3], b: [f32; 3], k: f32| [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * k);
        let gap = |a: [f32; 3], b: [f32; 3]| ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt();
        let mut t = t;
        let off = gap(t, own);
        if !(off > 1.0) {
            return t;
        }
        if let Some(h) = self.orbit_obstruct(pl, t, own) {
            t = mix(own, t, ((gap(h, own) - ORBIT_WALL_GAP) / off).clamp(0.0, 1.0));
        }
        let want = (ORBIT_MIN_REACH + ORBIT_WALL_GAP).min(dist);
        let far = |p: [f32; 3]| [0, 1, 2].map(|i| p[i] - back[i] * dist);
        let Some(h) = self.orbit_obstruct(pl, far(t), t) else { return t };
        let here = gap(h, t);
        if here >= want {
            return t;
        }
        let there = self.orbit_obstruct(pl, far(own), own).map_or(dist, |h| gap(h, own));
        mix(t, own, orbit_pull_back(here, there, want))
    }

    /// First-person eye: the head joint's world position, a little in
    /// front of the face, and the look direction `look` (the orbit's).
    fn fp_eye(&mut self, pl: u32, look: [f32; 3]) -> Option<([f32; 3], [f32; 3])> {
        let wm = self.read_u32(pl.wrapping_add(0xe0));
        if wm == 0 {
            return None;
        }
        let joint = |c: &mut Ctx, j: u32| {
            [0x30u32, 0x34, 0x38].map(|o| f32::from_bits(c.read_u32(wm.wrapping_add(j * 0x40 + o))))
        };
        if std::env::var_os("SOR_FP_DUMP").is_some() {
            let plp = [0u32, 4, 8].map(|o| f32::from_bits(self.read_u32(pl.wrapping_add(PL_POS + o))));
            let mut line = String::new();
            for j in 0..40 {
                let h = joint(self, j);
                line += &format!(" {j}:({:.0},{:.0},{:.0})", h[0] - plp[0], h[1] - plp[1], h[2] - plp[2]);
            }
            println!("FP joints{line}");
        }
        let head = joint(self, FP_HEAD_JOINT);
        if !head.iter().all(|x| x.is_finite()) {
            return None;
        }
        // Agrippa's skeleton has two joints at the eyes (21, 22): their
        // middle is the eye point; other skeletons use the head joint.
        let (a, b) = (joint(self, 21), joint(self, 22));
        let near = |p: [f32; 3]| p.iter().all(|x| x.is_finite()) && (0..3).map(|i| (p[i] - head[i]).powi(2)).sum::<f32>() < 30.0 * 30.0;
        let h = if near(a) && near(b) {
            [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0 - FP_EYE_UP, (a[2] + b[2]) / 2.0]
        } else {
            head
        };
        let fwd = [look[0], 0.0, look[2]];
        let n = fwd[0].hypot(fwd[2]).max(1e-6);
        let e = [h[0] + fwd[0] / n * FP_EYE_FORWARD, h[1] + FP_EYE_UP, h[2] + fwd[2] / n * FP_EYE_FORWARD];
        Some((e, look))
    }

    /// The player's lock-on target for the host (marker, toggle), read
    /// once a frame after the camera is placed.
    fn lock_record(&mut self) {
        let pl = self.call(GET_PLAYER, &[PLAYER_LIST as u64, 0, 0], &[]).0 as u32;
        // Nothing during in-engine cutscenes (their own cameras and crop).
        let out = if pl == 0 || self.read_u32(SYS_FLAGS) & 0x4000_0000 != 0 {
            None
        } else {
            let target = self.read_u32(pl.wrapping_add(PL_LOCKON));
            let held = self.read_u32(pl.wrapping_add(PL_PAD_ON)) & PAD_LOCKON != 0;
            let feet = [0u32, 4, 8].map(|o| f32::from_bits(self.read_u32(target.wrapping_add(PL_POS + o))));
            // The hips: the first joint's world matrix (`mModel.mpWmat`,
            // +0xe0; translation in its last row), which follows the body
            // down when it falls. Standing height over the feet if the
            // joints are not there.
            let wm = if target != 0 { self.read_u32(target.wrapping_add(0xe0)) } else { 0 };
            let hips = (wm != 0)
                .then(|| [0x30u32, 0x34, 0x38].map(|o| f32::from_bits(self.read_u32(wm.wrapping_add(o)))))
                .filter(|h| {
                    h.iter().all(|x| x.is_finite())
                        && (h[0] - feet[0]).hypot(h[2] - feet[2]) < 300.0
                        && (h[1] - feet[1]).abs() < 300.0
                });
            let pos = hips.unwrap_or([feet[0], feet[1] + 100.0, feet[2]]);
            let life = (target != 0)
                .then(|| (self.read_u16(target.wrapping_add(TARGET_LIFE)) as i16, self.read_u16(target.wrapping_add(TARGET_LIFE_MAX)) as i16))
                .filter(|&(_, max)| max > 0);
            (target != 0 && pos.iter().all(|x| x.is_finite())).then_some(LockOut { target, pos, held, life })
        };
        self.m().lock_out = out;
    }

    /// The stage's walls and floors between `from` and `to`: the hit
    /// nearest `to`, if any (see [`OBSTRUCT_CHECK_NEAR`]).
    fn orbit_obstruct(&mut self, pl: u32, from: [f32; 3], to: [f32; 3]) -> Option<[f32; 3]> {
        let mut m = sor_sim::rt::Mem::new(self);
        let fp = m.enter(0x30);
        for i in 0..3u32 {
            m.w_f32(fp + 4 * i, Ps2F32::from_bits(from[i as usize].to_bits()));
            m.w_f32(fp + 0x10 + 4 * i, Ps2F32::from_bits(to[i as usize].to_bits()));
        }
        m.w_f32(fp + 0xc, Ps2F32::from_bits(1f32.to_bits()));
        m.w_f32(fp + 0x1c, Ps2F32::from_bits(1f32.to_bits()));
        let hit = m
            .call(
                OBSTRUCT_CHECK_NEAR,
                &[pl as u64, (fp as i32) as i64 as u64, ((fp + 0x10) as i32) as i64 as u64, 3, ((fp + 0x20) as i32) as i64 as u64],
                &[],
            )
            .0 as u32
            != 0;
        let h = [0u32, 4, 8].map(|o| f32::from_bits(m.r_u32(fp + 0x20 + o)));
        m.leave(fp);
        (hit && h.iter().all(|x| x.is_finite())).then_some(h)
    }

    /// After the camera's right-stick read: puts the mouse look in its place.
    fn mouse_look(&mut self, int: &[u64]) {
        let below = self.stack.iter().rev().nth(1).copied();
        let caller = below.map_or(0, |f| f.0);
        let this = below.map_or(0, |f| f.1.int[0] as u32);
        let Some(cm) = self.m().cam_mouse else { return };
        // While the orbit has the camera the mouse turns it there; this
        // is for the frames it hands back to the game's camera.
        if self.m().orbit_state.is_some() && !self.m().orbit_aside {
            return;
        }
        if caller != CAM_CTRL_MOVE || int.get(3).map(|&a| a as u32) != Some(this.wrapping_add(0xec)) {
            return;
        }
        let rx = (cm.yaw.clamp(-4000, 4000) * 8) as i16;
        let ry = cm.pitch.clamp(-128, 128);
        // The game's camera-invert options (0x55140d bit 0 sideways, bit 1
        // up/down) negate `mPad_analog_*` after this read; the smoothed
        // `mCam_analog_*` is given the inverted value already, so the
        // smoothing sees no difference and the step lands exactly.
        let inv = self.read_u8(0x0055_140d);
        let crx = if inv & 1 != 0 { rx.wrapping_neg() } else { rx };
        let cry = if inv & 2 != 0 { ry.wrapping_neg() } else { ry };
        for (off, v) in [(0xec, rx), (0xf4, crx), (0xee, ry), (0xf6, cry)] {
            self.write_u16(this.wrapping_add(off), v as u16);
        }
        // A sideways bit is always set while the mouse has the camera: with
        // none, the camera swings itself back behind a running player,
        // fighting the mouse whenever it rests.
        let mut key = self.read_u32(this.wrapping_add(0xe0)) & !0xf000;
        key |= if rx >= 0 { 0x4000 } else { 0x8000 };
        if ry != 0 {
            key |= if ry < 0 { 0x1000 } else { 0x2000 };
        }
        self.write_u32(this.wrapping_add(0xe0), key);
    }

    /// Makes the cutscene at `ev` skippable for one call of the scheduler
    /// (not while it is starting: at `m290 == 0` the scheduler sets other
    /// state). Returns the saved words.
    fn force_skip(&mut self, ev: u32) -> Option<(u32, u32, u32)> {
        if self.read_u8(ev.wrapping_add(0x290)) == 0 {
            return None;
        }
        let saved = (
            self.read_u32(SYS_FLAGS),
            self.read_u32(PAD_TRG),
            self.read_u32(ev.wrapping_add(0x284)),
        );
        self.write_u32(SYS_FLAGS, saved.0 | 0x4000_0000);
        self.write_u32(PAD_TRG, saved.1 | 8);
        self.write_u32(ev.wrapping_add(0x284), saved.2 & !0x8000);
        Some(saved)
    }

    /// Marks the playing movie as seen so its own Start skip works (see
    /// [`MOVIE_TASK_MOVE`]); remembers the bit if it was not set before.
    fn force_movie_skip(&mut self) {
        let no = u32::from(self.read_u8(MOVIE_NO));
        let word = MOVIE_SEEN + (no / 32) * 4;
        let bit = 1u32 << (no % 32);
        let v = self.read_u32(word);
        if v & bit == 0 && self.m().movie_forced.is_none() {
            self.write_u32(word, v | bit);
            self.m().movie_forced = Some((word, bit));
        }
    }

    /// Puts back what [`Ctx::force_skip`] changed, keeping whatever else
    /// the scheduler wrote.
    fn unforce_skip(&mut self, ev: u32, saved: (u32, u32, u32)) {
        let f = self.read_u32(SYS_FLAGS);
        self.write_u32(SYS_FLAGS, (f & !0x4000_0000) | (saved.0 & 0x4000_0000));
        self.write_u32(PAD_TRG, saved.1);
        let st = self.read_u32(ev.wrapping_add(0x284));
        self.write_u32(ev.wrapping_add(0x284), st | (saved.2 & 0x8000));
    }

    /// Records a menu's `input_data` result and applies a cursor the host
    /// asked for. Args: this, now, up_key, down_key, num_max, num_min, ...
    fn menu_probe(&mut self, int: &[u64], ret: u64) -> u64 {
        // The caller is the entry below `input_data` on the call stack.
        let below = self.stack.iter().rev().nth(1).copied();
        let caller = below.map_or(0, |f| f.0);
        let caller_this = below.map_or(0, |f| f.1.int[0] as u32);
        let arg = |i: usize| int.get(i).copied().unwrap_or(0) as i32;
        let (max, min) = (arg(4), arg(5));
        let mut cursor = ret as i32;
        let probe = &mut self.m().menu;
        if let Some(want) = probe.set {
            if want.caller == caller && want.min == min && want.max == max {
                probe.set = None;
                cursor = want.cursor.clamp(min, max);
            }
        }
        probe.seen = Some(MenuCall { caller, caller_this, cursor, min, max });
        cursor as i64 as u64
    }

    /// The two libmpeg entries that call back into the game
    /// (`sceMpegDemuxPssRing` hands each PES packet to the game's stream
    /// callbacks, `sceMpegGetPicture` calls its "no data" callback to refill
    /// the IPU). The platform says which guest call to make; its result goes
    /// back to the platform until the entry returns.
    fn mpeg_call(&mut self, addr: u32, int: &[u64]) -> (u64, Ps2F32) {
        let mut ret = None;
        loop {
            let m = self.m();
            let step = if addr == mpeg::SCE_MPEG_DEMUX_PSS_RING {
                m.plat.mpeg.demux_step(&mut m.ram, int, ret)
            } else {
                m.plat.mpeg.host_pictures = m.pc_movies
                    && m.native.as_ref().is_some_and(|c| c.switches.get(sor_native::System::Movie) != sor_native::Mode::Gs);
                m.plat.mpeg.picture_step(&mut m.ram, int, ret)
            };
            match step {
                mpeg::Step::Return(v) => return (v, Ps2F32::ZERO),
                mpeg::Step::Call { func, args } => {
                    let a = args.map(|x| x as i32 as i64 as u64);
                    ret = Some(self.call(func, &a, &[]).0);
                }
            }
        }
    }

    /// Compiler-runtime routines outside the game's function map, which
    /// the map's functions call. Each is a few instructions; they are
    /// written here from the retail code (address and listing noted).
    fn boot_routine(&mut self, addr: u32, int: &[u64]) -> Option<(u64, Ps2F32)> {
        let arg = |i: usize| int.get(i).copied().unwrap_or(0) as u32;
        match addr {
            // 0x100330, called by mwInit with the static-constructor table
            // (0x4b0930..0x4b093c): `for (p = a0; p < a1; p++) (*p)();`
            0x0010_0330 => {
                let (mut p, end) = (arg(0), arg(1));
                while p < end {
                    let f = self.read_u32(p);
                    self.call(f, &[], &[]);
                    p += 4;
                }
                Some((0, Ps2F32::ZERO))
            }
            // DIntr / EIntr (0x118da0 / 0x118df0): the CPU interrupt
            // enable. Nothing interrupts a guest thread in the runtime
            // (handlers run only at kernel calls), so DIntr reports
            // "was enabled" and EIntr reports "was disabled", as a caller
            // that pairs them sees on hardware.
            0x0011_8da0 => Some((1, Ps2F32::ZERO)),
            0x0011_8df0 => Some((0, Ps2F32::ZERO)),
            // scePrintf (0x1119c8): debug output to the SIO; goes to the log.
            0x0011_19c8 => {
                let m = self.m();
                let (text, _) = sor_platform::printf::printf(&mut m.ram, arg(0), int.get(1..).unwrap_or(&[]));
                m.log.push(String::from_utf8_lossy(&text).into_owned());
                Some((0, Ps2F32::ZERO))
            }
            // __ptmf_scall (0x100390): the compiler's call through a pointer
            // to member function. The original takes the 12-byte entry
            // {this delta, vtable offset, function or vptr offset} in $t9,
            // which a guest call cannot carry, so ports pass the entry's
            // address as a third argument (see `hand_b_c_saveload`).
            // `this` is adjusted by the delta; a negative vtable offset means
            // a plain function, otherwise the target is read from the
            // vtable. $a1.. go to the target unchanged.
            0x0010_0390 if int.len() >= 3 => {
                let entry = arg(2);
                let delta = self.read_u32(entry);
                let voff = self.read_u32(entry + 4);
                let func = self.read_u32(entry + 8);
                let this = arg(0).wrapping_add(delta);
                let target = if (voff as i32) < 0 {
                    func
                } else {
                    let vptr = self.read_u32(this.wrapping_add(func));
                    self.read_u32(vptr.wrapping_add(voff))
                };
                let mut a = vec![this as i32 as i64 as u64];
                a.push(int[1]);
                Some(self.call(target, &a, &[]))
            }
            a if ctors::CTORS.contains(&a) => {
                let m = self.m();
                ctors::run(a, &mut m.ram);
                Some((0, Ps2F32::ZERO))
            }
            _ => None,
        }
    }

    /// Counts a load; a thread that only loads for long enough is waiting
    /// for an interrupt, so the frame ends here (see [`HostMsg::Spin`]).
    #[inline(always)]
    fn note_read(&mut self) {
        self.last_read = 0;
        self.quiet_reads += 1;
        if self.quiet_reads >= SPIN_READS && self.in_handler == 0 {
            self.spin_park();
        }
    }

    /// The thread has only loaded for long enough: ends the frame here.
    #[cold]
    #[inline(never)]
    fn spin_park(&mut self) {
        self.quiet_reads = 0;
        static LOG: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        if *LOG.get_or_init(|| std::env::var_os("SOR_SPIN_LOG").is_some()) {
            let stack: Vec<String> = self.stack.iter().rev().take(5).map(|f| describe(f.0)).collect();
            eprintln!("spin park: thread {} last read {:#x} in {}", self.tid, self.last_read, stack.join(" < "));
        }
        self.park = snap::Park::Spin;
        self.register();
        let m = self.m.take().expect("machine held");
        let _ = self.sched.host.send(HostMsg::Spin(m));
        self.wait_turn();
        // Another thread may have been picked after the VBlank.
        self.settle();
        self.park = snap::Park::Other;
    }

    // Inlined into each `Guest` read/write with its constant size; the rare
    // cases (hardware, scratchpad, frame regions) stay out of line.
    #[inline(always)]
    fn read_u64_any(&mut self, addr: u32, n: usize) -> u64 {
        // Nearly every load: main RAM, far from the spin limit. The rest is
        // out of line, so that this stays a handful of instructions.
        let quiet = self.quiet_reads + 1;
        if quiet < SPIN_READS && addr != SYS_VSYNC_FLAG {
            let a = addr as usize;
            if let Some(b) = self.m.as_ref().and_then(|m| m.ram.main.get(a..a + n)) {
                let v = match n {
                    1 => b[0] as u64,
                    2 => u16::from_le_bytes([b[0], b[1]]) as u64,
                    4 => u32::from_le_bytes(b.try_into().unwrap()) as u64,
                    _ => u64::from_le_bytes(b.try_into().unwrap()),
                };
                self.quiet_reads = quiet;
                self.last_read = addr;
                return v;
            }
        }
        match n {
            1 => self.read_slow::<1>(addr),
            2 => self.read_slow::<2>(addr),
            4 => self.read_slow::<4>(addr),
            _ => self.read_slow::<8>(addr),
        }
    }

    #[inline(never)]
    fn read_slow<const N: usize>(&mut self, addr: u32) -> u64 {
        self.read_checked(addr, N)
    }

    #[inline(always)]
    fn read_checked(&mut self, addr: u32, n: usize) -> u64 {
        if addr == SYS_VSYNC_FLAG && self.last_read == SYS_VSYNC_FLAG && self.quiet_reads > 0 {
            self.quiet_reads = self.quiet_reads.max(SPIN_READS - 1);
        }
        self.note_read();
        self.last_read = addr;
        // Fast path: plain main RAM (the common case), no region lookup.
        if (addr as usize) + n <= mem::RAM_SIZE {
            let a = addr as usize;
            let main = &self.m().ram.main;
            return match n {
                1 => main[a] as u64,
                2 => u16::from_le_bytes([main[a], main[a + 1]]) as u64,
                4 => u32::from_le_bytes(main[a..a + 4].try_into().unwrap()) as u64,
                _ => u64::from_le_bytes(main[a..a + 8].try_into().unwrap()),
            };
        }
        // Next most common: a local in this thread's frame region.
        let ram = &self.m().ram;
        let f = match n {
            1 => ram.frame_read::<1>(addr).map(|b| b[0] as u64),
            2 => ram.frame_read::<2>(addr).map(|b| u16::from_le_bytes(b) as u64),
            4 => ram.frame_read::<4>(addr).map(|b| u32::from_le_bytes(b) as u64),
            _ => ram.frame_read::<8>(addr).map(u64::from_le_bytes),
        };
        if let Some(v) = f {
            return v;
        }
        self.read_other(addr, n)
    }

    #[inline(never)]
    fn write_u128_slow(&mut self, addr: u32, v: u128) {
        self.quiet_reads = 0;
        if let Some(c) = self.m().native.as_mut() {
            c.record(addr, 16);
        }
        if self.m().writers.is_some() {
            self.note_write(addr, 16);
        }
        if let Region::Hw(a) = classify(addr) {
            if self.trial.is_some() {
                return;
            }
            // FIFO writes (VIF/GIF): two 64-bit halves.
            let m = self.m();
            m.plat.hw_write(&mut m.ram, a, v as u64);
            m.plat.hw_write(&mut m.ram, a + 8, (v >> 64) as u64);
            return;
        }
        self.m().ram.write_n::<16>(addr, v.to_le_bytes())
    }

    #[inline(never)]
    fn read_other(&mut self, addr: u32, n: usize) -> u64 {
        if let Region::Hw(a) = classify(addr) {
            // The game polls a timer to wait a few HBLANK ticks (sound
            // upload pacing). The machine has no cycle clock, so each poll
            // sees one tick pass: deterministic, and every such wait ends.
            if let Some(t) = timer_of(a) {
                let m = self.m();
                let v = m.timers[t] & 0xffff;
                m.timers[t] = m.timers[t].wrapping_add(1);
                return u64::from(v);
            }
            let v = self.m().plat.hw_read(a & !7);
            let sh = (a & 7) * 8;
            let v = v >> sh;
            return if n == 8 { v } else { v & ((1u64 << (n * 8)) - 1) };
        }
        let ram = &mut self.m().ram;
        match n {
            1 => ram.read_n::<1>(addr)[0] as u64,
            2 => u16::from_le_bytes(ram.read_n::<2>(addr)) as u64,
            4 => u32::from_le_bytes(ram.read_n::<4>(addr)) as u64,
            _ => u64::from_le_bytes(ram.read_n::<8>(addr)),
        }
    }

    #[inline(always)]
    fn write_any(&mut self, addr: u32, n: usize, v: u64) {
        // As for loads: main RAM with no tool watching, in line.
        let m = self.m.as_mut().expect("machine held by the running guest thread");
        if m.writers.is_none() {
            let a = addr as usize;
            if a + n <= mem::RAM_SIZE {
                m.ram.touch(a, n);
                let b = &mut m.ram.main[a..a + n];
                match n {
                    1 => b[0] = v as u8,
                    2 => b.copy_from_slice(&(v as u16).to_le_bytes()),
                    4 => b.copy_from_slice(&(v as u32).to_le_bytes()),
                    _ => b.copy_from_slice(&v.to_le_bytes()),
                }
                self.quiet_reads = 0;
                if let Some(c) = m.native.as_mut() {
                    c.record(addr, n as u32);
                }
                return;
            }
        }
        match n {
            1 => self.write_slow::<1>(addr, v),
            2 => self.write_slow::<2>(addr, v),
            4 => self.write_slow::<4>(addr, v),
            _ => self.write_slow::<8>(addr, v),
        }
    }

    #[inline(never)]
    fn write_slow<const N: usize>(&mut self, addr: u32, v: u64) {
        self.write_checked(addr, N, v)
    }

    #[inline(always)]
    fn write_checked(&mut self, addr: u32, n: usize, v: u64) {
        self.quiet_reads = 0;
        if let Some(c) = self.m().native.as_mut() {
            c.record(addr, n as u32);
        }
        if self.m().writers.is_some() {
            self.note_write(addr, n as u32);
        }
        // Fast path: plain main RAM (the common case), no region lookup.
        if (addr as usize) + n <= mem::RAM_SIZE {
            let a = addr as usize;
            let ram = &mut self.m().ram;
            ram.touch(a, n);
            let main = &mut ram.main;
            match n {
                1 => main[a] = v as u8,
                2 => main[a..a + 2].copy_from_slice(&(v as u16).to_le_bytes()),
                4 => main[a..a + 4].copy_from_slice(&(v as u32).to_le_bytes()),
                _ => main[a..a + 8].copy_from_slice(&v.to_le_bytes()),
            }
            return;
        }
        let ram = &mut self.m().ram;
        let done = match n {
            1 => ram.frame_write::<1>(addr, [v as u8]),
            2 => ram.frame_write::<2>(addr, (v as u16).to_le_bytes()),
            4 => ram.frame_write::<4>(addr, (v as u32).to_le_bytes()),
            _ => ram.frame_write::<8>(addr, v.to_le_bytes()),
        };
        if done {
            return;
        }
        self.write_other(addr, n, v)
    }

    #[inline(never)]
    fn write_other(&mut self, addr: u32, n: usize, v: u64) {
        if let Region::Hw(a) = classify(addr) {
            if self.trial.is_some() {
                return;
            }
            let m = self.m();
            if let Some(t) = timer_of(a) {
                m.timers[t] = v as u32 & 0xffff;
            }
            let dma_before = m.plat.hw.dma_write_count();
            m.plat.hw_write(&mut m.ram, a, v);
            if m.writers.is_some() {
                self.note_dma(dma_before);
            }
            return;
        }
        let ram = &mut self.m().ram;
        match n {
            1 => ram.write_n::<1>(addr, [v as u8]),
            2 => ram.write_n::<2>(addr, (v as u16).to_le_bytes()),
            4 => ram.write_n::<4>(addr, (v as u32).to_le_bytes()),
            _ => ram.write_n::<8>(addr, v.to_le_bytes()),
        }
    }

    fn call_inner(&mut self, addr: u32, int: &[u64], float: &[Ps2F32]) -> (u64, Ps2F32) {
        {
            let m = self.m();
            m.report.calls += 1;
            if m.report.first_call(addr) {
                let sched = Arc::clone(&self.sched);
                let m = self.m();
                if sor_sim::sdk::LIBRARY.iter().any(|p| p.addr == addr) {
                    // Library ports: checked by tools/sdk-check, not port-check.
                } else if pending().any(|p| p.addr == addr) {
                    m.report
                        .unverified
                        .insert(addr, (describe(addr), "pending (not comparable on the oracle)".into()));
                } else if let Some((name, st)) = sched.status.get(&addr) {
                    if st != "verified" {
                        m.report
                            .unverified
                            .insert(addr, (name.clone(), st.clone()));
                    }
                }
                if m.trace_first_calls {
                    eprintln!("[first] {}", describe(addr));
                }
            }
        }
        if addr == mpeg::SCE_MPEG_DEMUX_PSS_RING || addr == mpeg::SCE_MPEG_GET_PICTURE {
            return self.mpeg_call(addr, int);
        }
        if mpeg::UNGUARDED.contains(&addr) {
            let m = self.m();
            let v = m.plat.mpeg.call(&mut m.ram, addr, int).unwrap_or(0);
            return (v, Ps2F32::ZERO);
        }
        if let Some(e) = platform::entry(addr) {
            if self.trial.is_some() {
                return (self.system_trial(addr, e.name, int), Ps2F32::ZERO);
            }
            if e.how == platform::How::Stub {
                *self.m().report.stubs.entry(addr).or_default() += 1;
            }
            let m = self.m.as_mut().expect("machine held");
            let v = m.plat.call(&mut m.ram, addr, int).unwrap_or(0);
            {
                static KT: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
                if *KT.get_or_init(|| std::env::var_os("SOR_KTRACE").is_some()) {
                    let run = m.plat.kernel.running();
                    eprintln!("kt: t{} {} {:x?} -> {:#x} (next t{run})", self.tid, describe(addr), &int[..int.len().min(2)], v);
                }
            }
            for line in m.plat.log.drain(..) {
                m.log.push(String::from_utf8_lossy(&line).into_owned());
            }
            self.check_exit();
            self.park = snap::Park::Kernel(v);
            self.settle();
            self.park = snap::Park::Other;
            return (v, Ps2F32::ZERO);
        }
        if addr == MESSAGE_SET && std::env::var_os("SOR_MSG_TRACE").is_some() {
            // Test aid: every message box the game opens, and whether it
            // was kept closed.
            let no = int.get(1).copied().unwrap_or(0) as i64;
            eprintln!("[msg] set no={no} quiet={}", self.m().quiet_messages);
        }
        if addr == MESSAGE_SET && self.m().quiet_messages {
            // The box stays closed, but the answer is cleared as `set`
            // does: an answer left from before (3 = "save" at a save
            // book) would otherwise be read again and save in a loop. A box
            // still open closes, as `set` would have replaced it: a save
            // waits for that before it ends.
            let this = int.first().copied().unwrap_or(0) as u32;
            self.write_u16(this.wrapping_add(MESSAGE_ANSWER_OFFSET), 0xffff);
            if self.read_u16(this.wrapping_add(MESSAGE_FLAG_OFFSET)) != 0 {
                self.write_u32(this.wrapping_add(MESSAGE_REQ_OFFSET), 1);
            }
            return (0, Ps2F32::ZERO);
        }
        if self.m().pc_text {
            if let Some(r) = pcsave::hook(self, addr, int, float) {
                return r;
            }
        }
        if let Some(pc) = self.m().pc_boot {
            // The game's own card check runs only when the save folder
            // already holds saves (it loads them); otherwise it is skipped.
            let has_saves = self.m().plat.mc.cards[0].as_ref().is_some_and(|c| !c.nodes.is_empty());
            // With saves, the card check runs (it loads them) but quietly:
            // its "checking" and "loaded" boxes are not opened and their
            // waits are cut, so it is over in a few frames under the
            // content warning. An error (a damaged save) still shows its
            // messages, since those ask the player what to do.
            if addr == pcboot::SAVELOAD_BOOT && has_saves {
                let this = int.first().copied().unwrap_or(0) as u32;
                let quiet = self.read_u8(this.wrapping_add(SAVELOAD_ERR_PROC_FLAG)) == 0
                    && !self.m().pc_save.show_card_messages;
                if quiet {
                    self.write_u16(this.wrapping_add(SAVELOAD_MSG_TIMER), 0);
                }
                self.m().quiet_messages = quiet;
                self.m().in_boot_check = true;
                let f = registry().get(&addr).copied();
                let r = f.map(|f| f(self, int, float));
                self.m().in_boot_check = false;
                self.m().quiet_messages = false;
                if let Some(r) = r {
                    return r;
                }
            }
            // The opening movie skipped (logo shown): where the logo ends
            // and moves on to the movie, it goes to the title menu.
            if addr == pcboot::CAP_LOGO && pc.skip_intro && !pc.skip_logos {
                let this = int.first().copied().unwrap_or(0) as u32;
                if let Some(f) = registry().get(&addr).copied() {
                    let r = f(self, int, float);
                    if self.read_u8(this.wrapping_add(1)) == pcboot::TITLE_STEP_MOVIE {
                        self.write_u8(this.wrapping_add(1), pcboot::TITLE_STEP_MAIN);
                        self.write_u8(this.wrapping_add(2), 0);
                        self.write_u8(this.wrapping_add(3), 0);
                    }
                    return r;
                }
            }
            // The boot screens' first step (data load): when it hands over
            // to the language screen, that screen is replaced in the same
            // call, before anything draws it (else it showed for a frame).
            if addr == pcboot::PALSELECT_TASK_MOVE {
                let this = int.first().copied().unwrap_or(0) as u32;
                if self.read_u8(this.wrapping_add(1)) != pcboot::STEP_LANGUAGE {
                    if let Some(f) = registry().get(&addr).copied() {
                        let r = f(self, int, float);
                        if self.read_u8(this.wrapping_add(1)) == pcboot::STEP_LANGUAGE {
                            pcboot::hook(self, pc, has_saves, addr, int);
                        }
                        return r;
                    }
                }
            }
            if let Some(v) = pcboot::hook(self, pc, has_saves, addr, int) {
                return (v, Ps2F32::ZERO);
            }
        }
        if let Some(f) = ported(addr) {
            return f(self, int, float);
        }
        if let Some(r) = self.boot_routine(addr, int) {
            return r;
        }
        *self.m().report.unported.entry(addr).or_default() += 1;
        if self.sched.lenient {
            if self.m().report.unported[&addr] == 1 {
                eprintln!(
                    "[unported] call to {} returns 0 (lenient)\n{}",
                    describe(addr),
                    self.backtrace()
                );
            }
            return (0, Ps2F32::ZERO);
        }
        panic!(
            "call to unported address {}\nguest call stack:\n{}",
            describe(addr),
            self.backtrace()
        );
    }
}

/// Settings for a boot.
#[derive(Default)]
pub struct BootOptions {
    /// `PORT_STATUS.md` contents, to flag unverified ports on the path.
    pub port_status: Option<String>,
    /// Keep going past unported calls (they return 0).
    pub lenient: bool,
    /// Print each function the first time it runs.
    pub trace_first_calls: bool,
    /// Skip the language, video-mode and memory-card screens (PC boot).
    /// `None` runs the original screens.
    pub pc_boot: Option<pcboot::PcBoot>,
    /// Where the game's sound goes (the host audio device reads it).
    /// `None`: mixed and discarded.
    pub audio: Option<sor_audio::AudioOut>,
    /// Keep memory card 1 as files in this save folder, with backups (see
    /// [`savedir`]).
    /// `None` leaves the slot empty, as a console with no card.
    pub save_dir: Option<std::path::PathBuf>,
    /// Backups kept in the save folder (`None`: [`savedir::DEFAULT_BACKUPS`]).
    pub save_backups: Option<usize>,
}

/// What one frame produced.
#[derive(Default)]
pub struct FrameOut {
    pub packets: Vec<sor_platform::hw::DmaPacket>,
    pub writes: Vec<(u32, u64)>,
    pub log: Vec<String>,
    /// Native renderer: this frame's items and the guest memory each one
    /// owns (empty unless `SOR_NATIVE` is set; see [`native`]).
    pub native: Option<(sor_native::NativeFrame, Vec<(sor_native::ownership::Owner, Vec<std::ops::Range<u32>>)>)>,
}

/// State of the boot after a frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunState {
    Running,
    Exited(i32),
    Crashed(String),
}

/// A booted console, driven one VBlank at a time by the host loop.
pub struct Boot {
    m: Option<Box<Machine>>,
    sched: Arc<Sched>,
    rx: Receiver<HostMsg>,
    pub state: RunState,
    pub frames: u64,
    saves: Option<savedir::SaveStore>,
    /// The save folder while card writes are off ([`Boot::set_card_writes`]).
    saves_off: Option<savedir::SaveStore>,
    /// The frame of the last wide trial and where it had everyone but the
    /// players (address, word; see [`live`]).
    live_others: (u64, live::Others),
}

impl Boot {
    /// Loads the boot ELF (from `elf`, or from the disc's `SYSTEM.CNF`) and
    /// powers on. The main thread starts on the first [`Boot::frame`].
    pub fn new(
        mut disc: Box<dyn Disc + Send>,
        elf: Option<Vec<u8>>,
        opts: BootOptions,
    ) -> Result<Boot, String> {
        let elf = match elf {
            Some(e) => e,
            None => {
                let path = disc::boot_path(&mut *disc).ok_or("no BOOT2 in SYSTEM.CNF")?;
                disc::read_file(&mut *disc, &path).ok_or_else(|| {
                    format!("boot file {} not found", String::from_utf8_lossy(&path))
                })?
            }
        };
        let mut m = Box::new(Machine::new());
        let entry = mem::load_elf(&mut m.ram, &elf)?;
        if entry != 0x0010_0008 {
            return Err(format!("unexpected ELF entry {entry:#x}: not SLES_529.50 v1.00?"));
        }
        m.plat.disc = Some(disc);
        // The sim ticks at 60 Hz in real time whatever the game's video
        // mode, so the sound modules mix 800 frames per tick.
        m.plat.iop = Box::new(iop::SoundIop::new(opts.audio.clone().unwrap_or_default()));
        // 3D audio: a read-only hook that records where the game places
        // each effect. It does nothing until SOR_AUDIO3D/audio.ini turns
        // the spatial path on.
        sound3d::install(&mut m);
        // Texture table (sor_native::textab): a read-only hook on the
        // game's VRAM manager that files each texture once as it loads.
        vram_tex::install(&mut m);
        m.trace_first_calls = opts.trace_first_calls;
        m.pc_boot = opts.pc_boot;
        // Native renderer (SOR_NATIVE): capture items and tag DMA chunks.
        m.native = native::Capture::from_env();
        m.writers = writers::Writers::from_env();
        if m.writers.is_some() {
            m.plat.hw.set_tracking(true);
        }
        if m.native.is_some() {
            m.plat.hw.set_tracking(true);
        }
        m.pc_text = opts.save_dir.is_some();
        let saves = match &opts.save_dir {
            Some(dir) => {
                let keep = opts.save_backups.unwrap_or(savedir::DEFAULT_BACKUPS);
                let mut s = savedir::SaveStore::new(dir, keep);
                let card = s.load().map_err(|e| format!("save folder {}: {e}", dir.display()))?;
                m.log.extend(s.notes.drain(..).map(|n| n + "\n"));
                m.log.push(format!("[saves] memory card 1: {}\n", s.card_dir().display()));
                m.plat.mc.insert(0, Some(card));
                Some(s)
            }
            None => None,
        };
        let (htx, hrx) = channel();
        let sched = Arc::new(Sched {
            threads: Mutex::new(HashMap::new()),
            guests: fibers::start(),
            host: htx,
            status: opts
                .port_status
                .as_deref()
                .map(parse_port_status)
                .unwrap_or_default(),
            lenient: opts.lenient,
            parked: Mutex::new(HashMap::new()),
        });
        quiet_killed_threads();
        // Thread 0's region serves interrupt handlers run by the host loop.
        sor_sim::rt::set_frame_region(frame_top(0), FRAME_BANDS);
        Ok(Boot {
            m: Some(m),
            sched,
            rx: hrx,
            state: RunState::Running,
            frames: 0,
            saves,
            saves_off: None,
            live_others: Default::default(),
        })
    }

    /// Online, in a friend's game: their memory card is in the machine,
    /// so nothing the game saves may reach this PC's save folder. Off
    /// keeps the folder aside; on puts it back. The game sees no
    /// difference (the card in memory is written either way).
    pub fn set_card_writes(&mut self, on: bool) {
        if on {
            if self.saves.is_none() {
                self.saves = self.saves_off.take();
            }
        } else if self.saves.is_some() {
            self.saves_off = self.saves.take();
        }
    }

    pub fn machine(&mut self) -> Option<&mut Machine> {
        self.m.as_deref_mut()
    }

    /// A boot without a machine, to stand in the owner's place while the
    /// real one runs a frame ([`Boot::frame_waiting`]): `machine()` is None,
    /// as it is while the guest threads hold it.
    pub fn stand_in(&self) -> Boot {
        let (host, rx) = channel();
        Boot {
            m: None,
            sched: Arc::new(Sched {
                threads: Mutex::new(HashMap::new()),
                // It never runs a frame: no thread behind it.
                guests: channel().0,
                host,
                status: Default::default(),
                lenient: self.sched.lenient,
                parked: Mutex::new(HashMap::new()),
            }),
            rx,
            state: self.state.clone(),
            frames: self.frames,
            saves: None,
            saves_off: None,
            live_others: Default::default(),
        }
    }

    /// Runs guest threads until all of them wait, then returns. `waiting`
    /// is called now and then while they run.
    fn run_until_idle(&mut self, mut waiting: Option<&mut dyn FnMut()>) {
        loop {
            // Handlers queued by the VBlank run here, on the host loop.
            let m = self.m.take().expect("machine at host");
            let mut ctx = Ctx {
                m: Some(m),
                tid: 0,
                turn: None,
                sched: Arc::clone(&self.sched),
                in_handler: 1,
                quiet_reads: 0,
                last_read: 0,
        stack: Vec::new(),
                gen: 0,
                park: snap::Park::Other,
                resume: None,
                pending: None,
                trial: None,
            };
            let r = panic::catch_unwind(AssertUnwindSafe(|| {
                ctx.in_handler = 0;
                while let Some(h) = ctx.m().plat.kernel.take_handler() {
                    ctx.m().plat.kernel.enter_interrupt();
                    ctx.in_handler += 1;
                    let args: Vec<u64> =
                        h.args.iter().map(|&a| a as i32 as i64 as u64).collect();
                    ctx.call(h.addr, &args, &[]);
                    ctx.in_handler -= 1;
                    ctx.m().plat.kernel.leave_interrupt();
                }
            }));
            if let Err(p) = r {
                let msg = p
                    .downcast_ref::<String>()
                    .cloned()
                    .or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string()))
                    .unwrap_or_else(|| "panic".into());
                self.m = ctx.m.take();
                self.state = RunState::Crashed(format!("interrupt handler: {msg}"));
                return;
            }
            let m = ctx.m.take().expect("machine");
            if m.plat.kernel.idle() {
                self.m = Some(m);
                return;
            }
            let cur = m.plat.kernel.running();
            hand_to(&self.sched, m, cur);
            // A wake left over from a frame with a `waiting` call is
            // dropped (it only ever asks for that call).
            let msg = loop {
                let r = match waiting.as_deref_mut() {
                    Some(w) => recv_waiting(&self.rx, w),
                    None => recv_soon(&self.rx),
                };
                if !matches!(r, Ok(HostMsg::Wake)) {
                    break r;
                }
            };
            match msg {
                Ok(HostMsg::Idle(m)) => {
                    self.m = Some(m);
                    // New handlers may be queued (an alarm set this frame
                    // fires next VBlank, so normally none).
                    if self.m.as_ref().is_some_and(|m| m.plat.kernel.idle()) {
                        let pending = {
                            let k = &mut self.m.as_mut().expect("m").plat.kernel;
                            match k.take_handler() {
                                Some(h) => {
                                    k.queue_handler(h.addr, h.args);
                                    true
                                }
                                None => false,
                            }
                        };
                        if !pending {
                            return;
                        }
                    }
                }
                Ok(HostMsg::Spin(m)) => {
                    self.m = Some(m);
                    return;
                }
                Ok(HostMsg::Exited(m, code)) => {
                    self.m = Some(m);
                    self.state = RunState::Exited(code);
                    return;
                }
                Ok(HostMsg::Crash(m, msg)) => {
                    self.m = m;
                    self.state = RunState::Crashed(msg);
                    return;
                }
                Ok(HostMsg::Wake) => unreachable!("wakes are dropped above"),
                Err(_) => {
                    self.state = RunState::Crashed("all guest threads ended".into());
                    return;
                }
            }
        }
    }

    /// One field: the first call runs boot up to the first wait; each later
    /// call moves time one VBlank and runs the guest until it waits again.
    pub fn frame(&mut self) -> FrameOut {
        self.run_frame(None)
    }

    /// [`Boot::frame`], calling `waiting` about once a millisecond while
    /// the guest threads run the game (the host thread has nothing to do
    /// then). It cannot reach the machine, so the frame is the same.
    pub fn frame_waiting(&mut self, waiting: &mut dyn FnMut()) -> FrameOut {
        // [`wake_host`] reaches this frame's host loop while it runs.
        *WAKE.lock().unwrap_or_else(|e| e.into_inner()) = Some(self.sched.host.clone());
        let out = self.run_frame(Some(waiting));
        *WAKE.lock().unwrap_or_else(|e| e.into_inner()) = None;
        out
    }

    fn run_frame(&mut self, waiting: Option<&mut dyn FnMut()>) -> FrameOut {
        if self.state != RunState::Running {
            return FrameOut::default();
        }
        if self.frames > 0 {
            if let Some(m) = self.m.as_mut() {
                // Host-only views of EE memory for the sound mixer (the
                // IOP side sees only IOP memory): real-time music streams
                // and the area's reverb.
                sor_audio::rtmusic::set_descs(sor_audio::rtmusic::read_descs(&mut m.ram));
                {
                    use sor_platform::GuestMem;
                    let (a, b) = (m.ram.read_u16(0x4be2e8), m.ram.read_u16(0x4be2e0) as i16);
                    sor_audio::reverb::set_area(a, b);
                }
                m.plat.vblank();
                m.movie_quiet = m.movie_quiet.saturating_add(1);
            }
        }
        self.frames += 1;
        if let Some(m) = self.m.as_mut() {
            m.frame_no = self.frames;
            m.live_props.clear();
            m.live_cam_was = m.live_drawn.is_some().then(|| live::camera(m));
            if let Some(d) = m.live_drawn.as_mut() {
                d.clear();
            }
            if let Some(n) = m.live_fx.as_mut() {
                *n = Default::default();
            }
        }
        self.run_until_idle(waiting);
        let Some(m) = self.m.as_mut() else {
            return FrameOut::default();
        };
        if let Some(saves) = self.saves.as_mut() {
            if m.plat.mc.take_dirty().contains(&0) {
                if let Some(card) = &m.plat.mc.cards[0] {
                    if let Err(e) = saves.store(card) {
                        m.log.push(format!("[saves] could not write {}: {e}\n", saves.root.display()));
                    }
                    for n in saves.notes.drain(..) {
                        m.log.push(n + "\n");
                    }
                }
            }
            // What the save just made holds, kept beside the card.
            if let Some(info) = m.pc_save.saved_info.take() {
                if let Err(e) = pcsave::write_info(&saves.root, &info) {
                    m.log.push(format!("[saves] could not write the save's details: {e}\n"));
                }
            }
        }
        let frames = self.frames as u64;
        // SOR_DMA_ELIDE_LOG=1: vertex bytes left out of the capture
        // (`sor_platform::hw::Elide`), every 60 frames.
        {
            static LOG: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
            static SUM: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
            let b = m.plat.hw.elide.take_bytes();
            if *LOG.get_or_init(|| std::env::var_os("SOR_DMA_ELIDE_LOG").is_some()) {
                let total = SUM.fetch_add(b, std::sync::atomic::Ordering::Relaxed) + b;
                if frames % 60 == 59 {
                    let kept: usize = m.plat.hw.packets_bytes();
                    eprintln!("dma elide: {} KB/frame left out over the last 60 frames (this frame's capture {} KB)", total / 60 / 1024, kept / 1024);
                    SUM.store(0, std::sync::atomic::Ordering::Relaxed);
                }
            }
        }
        let out = FrameOut {
            packets: m.plat.hw.take_packets(),
            writes: m.plat.hw.take_log(),
            log: std::mem::take(&mut m.log),
            native: m.native.as_mut().map(|c| {
                c.keep_bodies(&m.ram);
                slow_parts::time("take frame", || {
                    let mut out = c.take_frame(frames);
                    native::late_camera(&mut out.0, &mut m.ram);
                    out
                })
            }),
        };
        // Effect animation frames sent this frame go out after its draws:
        // the next frame's textures show them.
        if sor_native::textab::enabled() {
            vram_tex::settle(&mut debug::RamGuest(&mut m.ram));
        }
        out
    }
}

/// `classMESSAGE`'s answer (1 yes, 2 no, 3 the save book's "save"; -1
/// none), cleared by `classMESSAGE::set` (0x218760).
const MESSAGE_ANSWER_OFFSET: u32 = 0x4f0e;
/// Whether one of its boxes is open, and the request to close it.
const MESSAGE_FLAG_OFFSET: u32 = 0x4f12;
const MESSAGE_REQ_OFFSET: u32 = 0x4f6c;

#[cfg(test)]
mod wake_tests {
    use super::*;

    /// A wake calls the waiting call at once (not after the 1 ms timeout)
    /// and is never handed to the host loop as a message.
    #[test]
    fn a_wake_calls_waiting_and_is_not_returned() {
        let (tx, rx) = channel::<HostMsg>();
        tx.send(HostMsg::Wake).unwrap();
        tx.send(HostMsg::Wake).unwrap();
        drop(tx);
        let mut calls = 0;
        let t = std::time::Instant::now();
        let r = recv_waiting(&rx, &mut || calls += 1);
        assert!(r.is_err(), "only wakes were sent, then the sender went");
        assert_eq!(calls, 2);
        assert!(t.elapsed() < Duration::from_millis(50));
    }

    /// Without a frame running with a waiting call, a wake goes nowhere.
    #[test]
    fn wake_host_without_a_frame_does_nothing() {
        *WAKE.lock().unwrap() = None;
        wake_host();
    }
}

#[cfg(test)]
mod orbit_wall_tests {
    use super::orbit_pull_back;

    #[test]
    fn the_target_comes_back_only_as_far_as_the_camera_needs() {
        // Room enough, or no more room at the player: it stays.
        assert_eq!(orbit_pull_back(80.0, 200.0, 65.0), 0.0);
        assert_eq!(orbit_pull_back(30.0, 20.0, 65.0), 0.0);
        // Half of the way gives the room.
        assert_eq!(orbit_pull_back(40.0, 90.0, 65.0), 0.5);
        // The player stands against the wall too: all the way, no further.
        assert_eq!(orbit_pull_back(5.0, 30.0, 65.0), 1.0);
    }
}

#[cfg(test)]
mod plain_tests {
    use super::*;

    /// Every `addr == NAME` in this file's call path is a function
    /// [`plain`] leaves to it.
    #[test]
    fn checked_functions_are_listed() {
        let src = include_str!("lib.rs").replace("\r\n", "\n");
        let list = src.split("const CHECKED: &[u32] = &[").nth(1).unwrap().split("];").next().unwrap();
        let mut n = 0;
        for name in ["fn call_checked(", "fn native_begin(", "fn call_inner("] {
            let body = src.split(name).nth(1).unwrap();
            let body = &body[..body.find("\n    }\n").unwrap()];
            for at in body.split("addr == ").skip(1) {
                let k: String = at.chars().take_while(|c| c.is_alphanumeric() || *c == '_' || *c == ':').collect();
                if k == "addr" {
                    continue;
                }
                n += 1;
                assert!(list.contains(&format!("{k},")) || k.starts_with("pcboot::"), "{k} is missing from CHECKED");
            }
        }
        assert!(n >= 12, "{n} checks found");
        // Without these a new game keeps saving into the file played last,
        // and Continue forgets which file it came from.
        for a in [pcsave::TITLE_TASK_INIT, pcsave::TITLE_TO_CONTINUE] {
            assert!(pcsave::HOOKED.contains(&a), "{a:#x} is missing from pcsave::HOOKED");
        }
        for a in CHECKED.iter().chain(pcboot::HOOKED).chain(pcsave::HOOKED).chain(native::OBSERVED) {
            assert!(plain(*a).is_none(), "{a:#x}");
        }
        assert!(plain(CAM_CTRL_MOVE).is_some());
        assert!(plain(CAM_CTRL_MOVE + 1).is_none() && plain(u32::MAX & !3).is_none());
    }
}
