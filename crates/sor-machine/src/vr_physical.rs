//! VR physical combat and props (F1 > Extras > VR): the sword follows the
//! real hand and hits where it touches; loose props can be grabbed and
//! thrown.
//!
//! Nothing here acts without a headset: the VR thread feeds hand poses
//! through [`Handle::feed`] every headset frame, and with no fresh poses
//! (flat play, VR off, both options Off) the hook writes nothing and the
//! game runs exactly as on the PS2.
//!
//! # Where the hand is in the game world
//!
//! The VR eyes are the game camera moved by the head (`sor-render` vr.rs:
//! play space x right, y up, z back, times `units_per_metre`, on the
//! camera's level heading). Hands go through the same map, so the blade is
//! where the player sees it: in first person from the camera
//! (`Machine::cam_ticks`), otherwise from Agrippa's eyes (joints 21/22)
//! with the head's offset taken out. The game world is y up and a body's
//! right is `forward x up` (checked on Agrippa: his sword hand, joint 19,
//! is on that side).
//!
//! # Sword (`sword`)
//!
//! The game's own blow test is a swept capsule: the weapon's hit work
//! (`classWEAPON::mHit` +0x4b0, `HIT_WORK` 192 bytes) holds the blade's two
//! world points (+0x20/+0x30) and last frame's (+0x40/+0x50), radii, axis
//! samples (+0x1c) and time samples (+0x1d), and `classHIT_MAN::hit_check`
//! (0x172af0) tests every queued work against every other once a frame.
//! A normal attack queues the weapon's work (`hit_entry` 0x172e50) for its
//! active frames with the attack's numbers (damage +0x68, attack attr
//! +0x70, stun +0x8c, ...).
//!
//! Just before `hit_check` this puts the blade where the real hand holds
//! it: the weapon's own blade points (its `pPos0`/`pPos1`, local to the
//! weapon; Agrippa's gladius is (0,0,0)-(0,0,60)) along the controller's
//! grip (-Z), swept from last frame's blade. During a button attack the
//! game's work is moved there; otherwise, while the blade moves faster than
//! a swing (1.8 m/s at the tip, re-armed under 0.9), the work is queued
//! with the numbers of the last attack the game itself made with a weapon
//! (or a light gladius slash), damage and stun scaled by speed. After
//! `hit_check` the work's flag and numbers go back, so the game never
//! queues it on its own. Each swing hits each target once
//! (`hit_check_main` 0x172550 is answered "no touch" for a target this
//! swing already hit). Everything after the touch is the game's: damage,
//! reactions, blood, hit stop, crowd, guard and parry rules.
//!
//! The arms follow the hands: right after `classMODEL_BASE::update_matrix`
//! (0x2223a0) poses the player (before it is drawn and before the weapon
//! and shield are placed on its mounts), the arm joints (`mpWmat`, and `mpWnmat` by the same
//! move) are set by two-bone IK: right shoulder 12, elbow 13, wrist 14,
//! sword mount 19; left 16, 17, 18, 20 (Agrippa's 24-joint skeleton,
//! checked against the parent table; other skeletons are left alone).
//! "Hands only" (the VR body option) instead puts each wrist exactly at
//! its controller and shrinks every other joint's skinning matrix to a
//! point on the line between the hands: body, head and upper arms vanish
//! from every renderer and the shadow, the forearms taper into the wrists. The
//! sword mount turns so the weapon's blade lies along the grip; the held
//! weapon is drawn on those joints, so the drawn blade is the hitting
//! blade.
//!
//! # Props (`props`)
//!
//! Loose weapons, shields and body parts are `classWEAPON` works on
//! `classWORK_MAN` list 4. Squeezing a grip near one (0.3 m) that nobody
//! holds takes it over: its state function (`weapon_move`'s table by
//! `mParent_jnt_status` +0x397) is skipped, its model takes its rotation
//! from `mDir_mat` (model attribute 0x8000) and it follows the hand.
//! Letting go throws it with the hand's speed; it flies under gravity,
//! bounces on the floor (`Adj_scr_floor_height_check` 0x1539e0 on the
//! stage's floor manager 0x4c8ad0) and, once still, goes back to the game
//! lying where it fell. Thrown props do no damage (v1).

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use sor_sim::guest::Guest;

use sor_native::items::Mat4;

use crate::hooks::{Call, CallHook, HookCx};

/// `classHIT_MAN::hit_check(this)`: every queued work against the others.
pub const HIT_CHECK: u32 = 0x0017_2af0;
use crate::coop::PLAYER_MOVE;
/// `classHIT_MAN::hit_check_main(this, pQue_main, pQue_sub)`: one pair.
pub const HIT_CHECK_MAIN: u32 = 0x0017_2550;
/// `classHIT_MAN::hit_entry(this, pHit)`: queues a `classHIT`'s live works.
pub const HIT_ENTRY: u32 = 0x0017_2e50;
/// `classMODEL_BASE::mCenter_r`: the view-clip sphere's radius.
const CENTER_R: u32 = 0x84;
/// The clip radius while the hands are posed (2.5 m at life size).
const WIDE_CLIP: f32 = 250.0;
/// `classMODEL_BASE::update_matrix(this)`: a model's joint matrices.
pub const UPDATE_MATRIX: u32 = 0x0022_23a0;
/// `Adj_scr_floor_height_check(pManager, pos, pIs_pos, pNormal)`.
const FLOOR_CHECK: u32 = 0x0015_39e0;
/// The stage's floor manager (as the effects use it).
const FLOOR_MAN: u32 = 0x004c_8ad0;
/// Scratchpad words for the floor check (the effects use the bottom).
const SCRATCH: u32 = 0x7000_3f00;
/// The hit queue: 64 x (classHIT*, HIT_WORK*).
const HIT_QUE: u32 = 0x004e_6e80;
/// `classWEAPON` state functions (`weapon_move`'s table).
const WEAPON_STATES: [u32; 11] =
    [0x1a5ba0, 0x1a5820, 0x1a57d0, 0x1a5480, 0x1a44d0, 0x1a4330, 0x1a4210, 0x1a3fb0, 0x1a3f90, 0x1a3ef0, 0x1a3e70];
const SYS_FLAGS: u32 = 0x004e_a16c;
const WORK_MAN: u32 = 0x004e_69e0;

// classPLAYER / classCHARACTER / classOBJ_MODEL
const MODEL: u32 = 0x50;
const POS: u32 = 0x90;
const DIR_MAT: u32 = 0x60;
const DIR_Y: u32 = 0xb2;
const WMAT: u32 = 0xe0;
const JNT_NUM: u32 = MODEL + 0x6a;
const JNT_PARENT: u32 = MODEL + 0x6c;
const WNMAT: u32 = MODEL + 0x164;
const ATTRIBUTE: u32 = 0x448;
const WEAPON_RH: u32 = 0x51c;
const WEAPON_LH: u32 = 0x520;
// classWEAPON
const WEP_OWNER: u32 = 0x384;
const WEP_STATUS: u32 = 0x397;
const WEP_HIT: u32 = 0x4b0;
// HIT_WORK
const HW_BE: u32 = 0;
const HW_PARENT: u32 = 4;
const HW_P0: u32 = 0xc;
const HW_P1: u32 = 0x10;
const HW_AXES: u32 = 0x1c;
const HW_TIMES: u32 = 0x1d;
const HW_WORLD0: u32 = 0x20;
const HW_WORLD1: u32 = 0x30;
const HW_OLD0: u32 = 0x40;
const HW_OLD1: u32 = 0x50;

/// Blade tip speeds (m/s): a swing starts above `ON`, ends under `OFF`.
const SWING_ON: f32 = 1.8;
const SWING_OFF: f32 = 0.9;
/// Ticks without a new pose before the hands count as gone.
const STALE: u32 = 20;
/// Grip squeeze to grab, and to let go.
const GRAB: f32 = 0.6;
const LET_GO: f32 = 0.35;
/// Grab reach (m).
const REACH: f32 = 0.3;
/// Throws a little harder than the hand (the game's world is big).
const THROW_BOOST: f32 = 1.3;
/// Fastest throw (m/s): tracking glitches do not fling props away.
const MAX_THROW: f32 = 20.0;

pub type V3 = [f32; 3];

/// A pose in the headset's play space (OpenXR: metres, x right, y up, z
/// back; rotation x, y, z, w).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pose {
    pub pos: V3,
    pub rot: [f32; 4],
}

/// The headset's latest hands, as the VR thread feeds them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Input {
    pub head: Option<Pose>,
    /// Left, right grip poses.
    pub hands: [Option<Pose>; 2],
    /// Grip squeeze, left and right (0..1).
    pub grip: [f32; 2],
    /// Game units per metre (the VR world scale).
    pub units_per_metre: f32,
}

#[derive(Default)]
struct Shared {
    /// An online game runs: the hands stay out of it (see `set_online`).
    online: AtomicBool,
    sword: AtomicBool,
    props: AtomicBool,
    /// Hands only: the player's body hidden, the hands (and what they
    /// hold) where the controllers are, like most VR games.
    hands_only: AtomicBool,
    roll_bits: AtomicU32,
    input: Mutex<(u64, Option<Input>)>,
    hits: AtomicU32,
    grabs: AtomicU32,
    holding: [AtomicBool; 2],
    log_on: AtomicBool,
    log: Mutex<Vec<String>>,
    /// The last tick's play space -> world map (tests aim with it).
    world: Mutex<Option<World>>,
}

/// The host's handle: settings, hand poses in, feedback out.
#[derive(Clone, Default)]
pub struct Handle(Arc<Shared>);

impl Handle {
    /// Online: this PC's hands reach only this PC's copy of the game, so
    /// the real blade, grabbed props and the hidden body would make the
    /// games drift apart. The sword is swung by gesture (a button) then.
    pub fn set_online(&self, on: bool) {
        self.0.online.store(on, Ordering::Relaxed);
    }
    fn offline(&self) -> bool {
        !self.0.online.load(Ordering::Relaxed)
    }
    pub fn set_sword(&self, on: bool) {
        self.0.sword.store(on, Ordering::Relaxed);
    }
    pub fn set_props(&self, on: bool) {
        self.0.props.store(on, Ordering::Relaxed);
    }
    pub fn sword(&self) -> bool {
        self.offline() && self.0.sword.load(Ordering::Relaxed)
    }
    pub fn props(&self) -> bool {
        self.offline() && self.0.props.load(Ordering::Relaxed)
    }
    /// Hands only (body hidden) or the full body with arms that reach.
    pub fn set_hands_only(&self, on: bool) {
        self.0.hands_only.store(on, Ordering::Relaxed);
    }
    pub fn hands_only(&self) -> bool {
        self.offline() && self.0.hands_only.load(Ordering::Relaxed)
    }
    /// Turns the drawn sword about its blade (degrees), in case the
    /// controller's grip and the gladius's flat disagree on a headset.
    pub fn set_roll(&self, deg: f32) {
        self.0.roll_bits.store(deg.to_bits(), Ordering::Relaxed);
    }
    /// The latest hands (`None`: the headset stopped).
    pub fn feed(&self, input: Option<Input>) {
        let mut g = self.0.input.lock().unwrap_or_else(|e| e.into_inner());
        g.0 += 1;
        g.1 = input;
    }
    /// Counts the feeds: another number means newer hands.
    pub fn fed(&self) -> u64 {
        self.0.input.lock().unwrap_or_else(|e| e.into_inner()).0
    }
    /// Blows the real blade has landed (for a buzz on each).
    pub fn hits(&self) -> u32 {
        self.0.hits.load(Ordering::Relaxed)
    }
    /// Props picked up so far.
    pub fn grabs(&self) -> u32 {
        self.0.grabs.load(Ordering::Relaxed)
    }
    /// Hand 0 (left) / 1 (right) holds a prop: its grip is not a button.
    pub fn holding(&self, hand: usize) -> bool {
        self.0.holding[hand & 1].load(Ordering::Relaxed)
    }
    pub fn set_log(&self, on: bool) {
        self.0.log_on.store(on, Ordering::Relaxed);
    }
    /// The play space -> world map the hook used last (tests).
    pub fn world(&self) -> Option<World> {
        *self.0.world.lock().unwrap_or_else(|e| e.into_inner())
    }
    pub fn take_log(&self) -> Vec<String> {
        std::mem::take(&mut *self.0.log.lock().unwrap_or_else(|e| e.into_inner()))
    }
}

/// The game's handle (the settings menu sets it, the VR thread feeds it).
pub fn global() -> &'static Handle {
    static H: std::sync::OnceLock<Handle> = std::sync::OnceLock::new();
    H.get_or_init(Handle::default)
}

// ---------- small vector maths (row vectors, as the game's matrices) ----------

fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn scale(a: V3, s: f32) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}
fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn close_to(a: V3, b: V3, eps: f32) -> bool {
    len(sub(a, b)) < eps
}
fn len(a: V3) -> f32 {
    dot(a, a).sqrt()
}
fn norm(a: V3) -> Option<V3> {
    let l = len(a);
    (l > 1e-6 && l.is_finite()).then(|| scale(a, 1.0 / l))
}

/// Rotates `v` by the unit quaternion `q` (x, y, z, w).
pub fn qrot(q: [f32; 4], v: V3) -> V3 {
    let u = [q[0], q[1], q[2]];
    let w = q[3];
    let t = scale(cross(u, v), 2.0);
    add(add(v, scale(t, w)), cross(u, t))
}

/// 3x3 rotation, rows = where the local x, y, z axes go (`v_world = v M`).
type M3 = [V3; 3];

fn m3_mul(a: &M3, b: &M3) -> M3 {
    std::array::from_fn(|r| std::array::from_fn(|c| (0..3).map(|k| a[r][k] * b[k][c]).sum()))
}
fn m3_t(a: &M3) -> M3 {
    std::array::from_fn(|r| std::array::from_fn(|c| a[c][r]))
}
fn vm(v: V3, m: &M3) -> V3 {
    std::array::from_fn(|c| v[0] * m[0][c] + v[1] * m[1][c] + v[2] * m[2][c])
}

/// The rotation (row convention) that turns direction `a` onto `b`.
fn rot_between(a: V3, b: V3) -> M3 {
    let id: M3 = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    let (Some(a), Some(b)) = (norm(a), norm(b)) else { return id };
    let c = dot(a, b).clamp(-1.0, 1.0);
    let axis = cross(a, b);
    let s = len(axis);
    let k = if s < 1e-6 {
        if c > 0.0 {
            return id;
        }
        // Half turn about any axis across `a`.
        let p = if a[0].abs() < 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
        norm(cross(a, p)).unwrap_or([0.0, 0.0, 1.0])
    } else {
        scale(axis, 1.0 / s)
    };
    let (sn, cs) = if s < 1e-6 { (0.0f32, -1.0f32) } else { (s, c) };
    let t = 1.0 - cs;
    let [x, y, z] = k;
    // Column-convention Rodrigues (R a = b), then transposed for rows.
    let r: M3 = [
        [t * x * x + cs, t * x * y - sn * z, t * x * z + sn * y],
        [t * x * y + sn * z, t * y * y + cs, t * y * z - sn * x],
        [t * x * z - sn * y, t * y * z + sn * x, t * z * z + cs],
    ];
    m3_t(&r)
}

/// An orthonormal frame with `z` along `fwd` and `x` as close to `side` as
/// it can be (rows x, y, z).
fn frame_from(fwd: V3, side: V3) -> Option<M3> {
    let z = norm(fwd)?;
    let x = norm(sub(side, scale(z, dot(side, z))))?;
    let y = cross(z, x);
    Some([x, y, z])
}

/// A wrist's world rotation (rows: the model's x, y, z) from its
/// controller's grip axes (rows x, y, z in the world). The bind pose is a
/// T-pose facing +Z with every joint unrotated: fingers out along -x
/// (right) / +x (left), palms down, thumbs forward. The grip pose has -Z
/// from little finger to thumb, +X to the user's right and fingers along
/// -Y when the hand is open.
fn hand_rot(grip: &M3, side: usize) -> M3 {
    let [x, y, z] = *grip;
    if side == 1 {
        [y, x, scale(z, -1.0)]
    } else {
        [scale(y, -1.0), scale(x, -1.0), scale(z, -1.0)]
    }
}

/// A game matrix (4 rows of 4 floats, translation last).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Mat {
    r: M3,
    t: V3,
}

fn read_v3(g: &mut dyn Guest, a: u32) -> V3 {
    [0u32, 4, 8].map(|o| f32::from_bits(g.read_u32(a + o)))
}
fn write_v3(g: &mut dyn Guest, a: u32, v: V3) {
    for (i, x) in v.into_iter().enumerate() {
        g.write_u32(a + 4 * i as u32, x.to_bits());
    }
}
fn read_mat(g: &mut dyn Guest, a: u32) -> Mat {
    Mat { r: [read_v3(g, a), read_v3(g, a + 16), read_v3(g, a + 32)], t: read_v3(g, a + 48) }
}
fn write_mat(g: &mut dyn Guest, a: u32, m: &Mat) {
    for (i, row) in m.r.iter().enumerate() {
        write_v3(g, a + 16 * i as u32, *row);
    }
    write_v3(g, a + 48, m.t);
}

/// `a` then `b` (row convention: `v a b`).
fn mat_mul(a: &Mat, b: &Mat) -> Mat {
    Mat { r: m3_mul(&a.r, &b.r), t: add(vm(a.t, &b.r), b.t) }
}

/// Inverse of an affine matrix (the game's may carry a scale).
fn mat_inv(a: &Mat) -> Option<Mat> {
    let m = &a.r;
    let det = m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1]) - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
        + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0]);
    if det.abs() < 1e-12 || !det.is_finite() {
        return None;
    }
    let inv: M3 = [
        [(m[1][1] * m[2][2] - m[1][2] * m[2][1]) / det, (m[0][2] * m[2][1] - m[0][1] * m[2][2]) / det, (m[0][1] * m[1][2] - m[0][2] * m[1][1]) / det],
        [(m[1][2] * m[2][0] - m[1][0] * m[2][2]) / det, (m[0][0] * m[2][2] - m[0][2] * m[2][0]) / det, (m[0][2] * m[1][0] - m[0][0] * m[1][2]) / det],
        [(m[1][0] * m[2][1] - m[1][1] * m[2][0]) / det, (m[0][1] * m[2][0] - m[0][0] * m[2][1]) / det, (m[0][0] * m[1][1] - m[0][1] * m[1][0]) / det],
    ];
    Some(Mat { r: inv, t: scale(vm(a.t, &inv), -1.0) })
}

/// Unit-length rows (a joint's pure rotation) and the row lengths.
fn split_scale(r: &M3) -> (M3, V3) {
    let l = [len(r[0]), len(r[1]), len(r[2])];
    (std::array::from_fn(|i| if l[i] > 1e-6 { scale(r[i], 1.0 / l[i]) } else { r[i] }), l)
}

// ---------- play space -> game world ----------

/// The map from the headset's play space to the game world this tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct World {
    pub base: V3,
    pub right: V3,
    pub up: V3,
    pub fwd: V3,
    pub units: f32,
}

impl World {
    /// `fwd`: the view's heading (only its level part is used).
    pub fn new(base: V3, fwd: V3, units: f32) -> Option<World> {
        let up = [0.0, 1.0, 0.0];
        let fwd = norm([fwd[0], 0.0, fwd[2]])?;
        Some(World { base, right: cross(fwd, up), up, fwd, units })
    }
    /// A play-space direction in the world.
    pub fn dir(&self, d: V3) -> V3 {
        add(add(scale(self.right, d[0]), scale(self.up, d[1])), scale(self.fwd, -d[2]))
    }
    /// A play-space point in the world.
    pub fn point(&self, p: V3) -> V3 {
        add(self.base, scale(self.dir(p), self.units))
    }
    /// A world point in the play space.
    pub fn to_play(&self, p: V3) -> V3 {
        let d = scale(sub(p, self.base), 1.0 / self.units);
        [dot(d, self.right), dot(d, self.up), -dot(d, self.fwd)]
    }
    /// A play-space rotation as world rows (the grip's x, y, z axes).
    pub fn rot(&self, q: [f32; 4]) -> M3 {
        [self.dir(qrot(q, [1.0, 0.0, 0.0])), self.dir(qrot(q, [0.0, 1.0, 0.0])), self.dir(qrot(q, [0.0, 0.0, 1.0]))]
    }
}

// ---------- two-bone IK ----------

/// Where the elbow goes for a shoulder `s`, wrist target `t`, bone
/// lengths `l1`, `l2`, bending toward `pole` (the current elbow). Returns
/// (elbow, wrist): the wrist is pulled in if the target is out of reach.
pub fn two_bone(s: V3, t: V3, l1: f32, l2: f32, pole: V3) -> Option<(V3, V3)> {
    let to = sub(t, s);
    let d0 = len(to);
    let dir = norm(to)?;
    let d = d0.clamp((l1 - l2).abs() + 1e-3, l1 + l2 - 1e-3);
    let wrist = add(s, scale(dir, d));
    let a = (l1 * l1 - l2 * l2 + d * d) / (2.0 * d);
    let h = (l1 * l1 - a * a).max(0.0).sqrt();
    let pv = sub(pole, s);
    let side = norm(sub(pv, scale(dir, dot(pv, dir))))
        .or_else(|| norm(cross(dir, [1.0, 0.0, 0.0])))
        .or_else(|| norm(cross(dir, [0.0, 0.0, 1.0])))?;
    Some((add(add(s, scale(dir, a)), scale(side, h)), wrist))
}

/// One arm: shoulder, elbow, wrist, hand (mount) joints and their parents.
#[derive(Clone, Copy, Debug)]
struct Arm {
    joints: [u32; 4],
    parents: [i8; 4],
}

const RIGHT_ARM: Arm = Arm { joints: [12, 13, 14, 19], parents: [11, 12, 13, 14] };
const LEFT_ARM: Arm = Arm { joints: [16, 17, 18, 20], parents: [15, 16, 17, 18] };
const AGRIPPA_JOINTS: u16 = 24;

/// What the arm's hand should do.
#[derive(Clone, Copy, Debug)]
struct ArmGoal {
    /// The mount joint's position (grip).
    at: V3,
    /// The mount joint's rotation (rows), or `None` to keep it rigid with
    /// the forearm.
    rot: Option<M3>,
}

/// The arm's new joint matrices: `w` the current world matrices of the
/// four joints. Rotations keep each joint's scale.
fn solve_arm(w: &[Mat; 4], goal: &ArmGoal) -> Option<[Mat; 4]> {
    let [s, e, wr, h] = [w[0].t, w[1].t, w[2].t, w[3].t];
    let (l1, l2) = (len(sub(e, s)), len(sub(wr, e)));
    if l1 < 1e-3 || l2 < 1e-3 {
        return None;
    }
    let (r14, sc14) = split_scale(&w[2].r);
    let (r19, sc19) = split_scale(&w[3].r);
    // The mount relative to the wrist (fixed by the skeleton).
    let off_l = vm(sub(h, wr), &m3_t(&r14));
    let rel = m3_mul(&r19, &m3_t(&r14));
    // Wrist target: from the mount goal, or (no rotation goal) from the
    // grip with the hand's current offset.
    let wrist_rot_goal = goal.rot.map(|r| m3_mul(&m3_t(&rel), &r));
    let wrist_t = match wrist_rot_goal {
        Some(r) => sub(goal.at, vm(off_l, &r)),
        None => sub(goal.at, sub(h, wr)),
    };
    let (e2, w2) = two_bone(s, wrist_t, l1, l2, e)?;
    let q1 = rot_between(sub(e, s), sub(e2, s));
    let fore = vm(sub(wr, e), &q1);
    let q2 = rot_between(fore, sub(w2, e2));
    let shoulder = Mat { r: m3_mul(&w[0].r, &q1), t: s };
    let elbow = Mat { r: m3_mul(&m3_mul(&w[1].r, &q1), &q2), t: e2 };
    let wrist_r = wrist_rot_goal.unwrap_or_else(|| m3_mul(&m3_mul(&r14, &q1), &q2));
    let mount_r = m3_mul(&rel, &wrist_r);
    let rescale = |r: M3, sc: V3| -> M3 { std::array::from_fn(|i| scale(r[i], sc[i])) };
    let wrist = Mat { r: rescale(wrist_r, sc14), t: w2 };
    let mount = Mat { r: rescale(mount_r, sc19), t: add(w2, vm(off_l, &wrist_r)) };
    Some([shoulder, elbow, wrist, mount])
}

// ---------- the hook ----------

/// The attack numbers a blow carries (`HIT_WORK` +0x68..+0xb8).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Blow {
    damage: u16,
    momentum: u16,
    attr: u64,
    cut: u8,
    oil: i16,
    stop: u8,
    stun: i16,
    honey: i16,
    ex: u64,
}

/// A light gladius slash, as the game made one in the first arena.
const LIGHT_SLASH: Blow =
    Blow { damage: 90, momentum: 0, attr: 0x0000_0108_0200_0002, cut: 9, oil: 0, stop: 2, stun: 200, honey: 0, ex: 0x0100_0031_0000_0000 };

fn read_blow(g: &mut dyn Guest, w: u32) -> Blow {
    Blow {
        damage: g.read_u16(w + 0x68),
        momentum: g.read_u16(w + 0x6c),
        attr: g.read_u64(w + 0x70),
        cut: g.read_u8(w + 0x80),
        oil: g.read_i16(w + 0x82),
        stop: g.read_u8(w + 0x86),
        stun: g.read_i16(w + 0x8c),
        honey: g.read_i16(w + 0xa8),
        ex: g.read_u64(w + 0xb0),
    }
}
fn write_blow(g: &mut dyn Guest, w: u32, b: &Blow) {
    g.write_u16(w + 0x68, b.damage);
    g.write_u16(w + 0x6c, b.momentum);
    g.write_u64(w + 0x70, b.attr);
    g.write_u8(w + 0x80, b.cut);
    g.write_u16(w + 0x82, b.oil as u16);
    g.write_u8(w + 0x86, b.stop);
    g.write_u16(w + 0x8c, b.stun as u16);
    g.write_u16(w + 0xa8, b.honey as u16);
    g.write_u64(w + 0xb0, b.ex);
}

/// Speed scaling of a blow: half at a slow swing, up to 1.6x at a fast one.
pub fn blow_scale(speed: f32) -> f32 {
    (speed / 3.5).clamp(0.5, 1.6)
}

fn scaled(b: &Blow, k: f32) -> Blow {
    Blow { damage: (b.damage as f32 * k).round().clamp(1.0, 65535.0) as u16, stun: (b.stun as f32 * k).round().clamp(0.0, 32767.0) as i16, ..*b }
}

/// A prop in a hand.
#[derive(Clone, Copy, Debug)]
struct Held {
    obj: u32,
    /// Its position and rotation in the hand's frame.
    off: V3,
    rot: M3,
    saved: Saved,
}

/// What a prop was before it was taken over.
#[derive(Clone, Copy, Debug)]
struct Saved {
    status: i8,
    rno: u32,
    dir: [u16; 3],
    attr: u32,
}

/// A thrown prop.
#[derive(Clone, Copy, Debug)]
struct Flying {
    obj: u32,
    vel: V3,
    spin: M3,
    rot: M3,
    saved: Saved,
    ticks: u32,
}

/// What the sword drove this frame (for the after-check and the filter).
#[derive(Clone, Copy, Debug, Default)]
struct Drive {
    work: u32,
    /// Queued by this hook: flag and numbers to put back.
    restore: Option<(u8, Blow, i8, i8)>,
}

struct PhysHook {
    sh: Handle,
    seq: u64,
    stale: u32,
    input: Option<Input>,
    tick: u64,
    prev_tip: Option<V3>,
    prev_blade: Option<(V3, V3)>,
    swinging: bool,
    swing_hits: Vec<u32>,
    drive: Drive,
    template: Option<Blow>,
    held: [Option<Held>; 2],
    flying: Vec<Flying>,
    hand_hist: [VecDeque<V3>; 2],
    grip_was: [f32; 2],
    /// The held weapon's fixed turn on its mount (weapon rows = turn x
    /// mount rows), measured when both matrices are of the same frame.
    turn: Option<(u32, M3)>,
    /// The player model's view-clip radius, widened while the hands are
    /// posed (model, original bits): the game culls the whole model, and
    /// the weapon on it, by a sphere round the hips, which a first-person
    /// eye is inside of or above, so the hands in front would not draw.
    widened: Option<(u32, u32)>,
    /// While a trial runs ([`crate::live`]): what it changes, from before.
    trial: Option<Box<Kept>>,
    /// In a trial: the props are still where the step left them.
    ahead: bool,
}

/// See [`PhysHook::trial`].
struct Kept {
    input: Option<Input>,
    widened: Option<(u32, u32)>,
    flying: Vec<Flying>,
}

/// Installs the hook (it does nothing without hand poses).
pub fn install(m: &mut crate::Machine, sh: Handle) {
    let set = m.hooks.get_or_insert_with(|| Box::new(crate::hooks::Hooks::new()));
    set.add(Box::new(PhysHook {
        sh,
        seq: 0,
        stale: STALE,
        input: None,
        tick: 0,
        prev_tip: None,
        prev_blade: None,
        swinging: false,
        swing_hits: Vec::new(),
        drive: Drive::default(),
        template: None,
        held: [None; 2],
        flying: Vec::new(),
        hand_hist: [VecDeque::new(), VecDeque::new()],
        grip_was: [0.0; 2],
        turn: None,
        widened: None,
        trial: None,
        ahead: false,
    }));
}

fn player(g: &mut dyn Guest) -> Option<u32> {
    let pl = g.read_u32(crate::coop::PLAYER_SLOTS);
    if pl == 0 || g.read_u64(pl + ATTRIBUTE) & 0xc0 != 0 || g.read_u32(SYS_FLAGS) & 0x4000_0000 != 0 {
        return None;
    }
    Some(pl)
}

/// A prop's place (`DIR_MAT` and `POS`) as one matrix.
fn prop_mat(g: &mut dyn Guest, obj: u32) -> Mat4 {
    let row = |v: V3, w: f32| [v[0], v[1], v[2], w];
    let r = [0, 16, 32].map(|i| row(read_v3(g, obj + DIR_MAT + i), 0.0));
    [r[0], r[1], r[2], row(read_v3(g, obj + POS), 1.0)]
}

fn joint(g: &mut dyn Guest, pl: u32, j: u32) -> Option<V3> {
    let wm = g.read_u32(pl + WMAT);
    if wm == 0 || j >= g.read_u16(pl + JNT_NUM) as u32 {
        return None;
    }
    Some(read_v3(g, wm + j * 64 + 0x30)).filter(|p| p.iter().all(|x| x.is_finite()))
}

/// Agrippa's skeleton (24 joints, the arm chains as expected).
fn agrippa(g: &mut dyn Guest, pl: u32) -> bool {
    if g.read_u16(pl + JNT_NUM) != AGRIPPA_JOINTS {
        return false;
    }
    let par = g.read_u32(pl + JNT_PARENT);
    par != 0
        && [RIGHT_ARM, LEFT_ARM]
            .iter()
            .all(|a| a.joints.iter().zip(a.parents).all(|(&j, p)| g.read_i8(par + j) == p))
}

impl PhysHook {
    fn log(&self, s: String) {
        if self.trial.is_none() && self.sh.0.log_on.load(Ordering::Relaxed) {
            self.sh.0.log.lock().unwrap_or_else(|e| e.into_inner()).push(s);
        }
    }

    /// Picks up a new feed once a tick; `None` once it went stale.
    fn refresh(&mut self) {
        let (seq, inp) = *self.sh.0.input.lock().unwrap_or_else(|e| e.into_inner());
        if seq != self.seq {
            self.seq = seq;
            self.stale = 0;
            self.input = inp;
        } else {
            self.stale = self.stale.saturating_add(1);
        }
        if self.stale >= STALE || !self.sh.offline() {
            self.input = None;
        }
    }

    /// The play space -> world map now.
    fn world(&self, cx: &mut HookCx<'_>, pl: u32, inp: &Input) -> Option<World> {
        let (fp, cam) = cx.with_machine(|m| {
            let r = (m.first_person, m.cam_ticks[1]);
            (m, r)
        });
        let g = cx.guest();
        let u = if inp.units_per_metre > 1.0 { inp.units_per_metre } else { 100.0 };
        let eyes = match (joint(g, pl, 21), joint(g, pl, 22)) {
            (Some(a), Some(b)) if agrippa(g, pl) => Some(scale(add(a, b), 0.5)),
            _ => joint(g, pl, 10),
        };
        let fwd = match (cam, eyes, joint(g, pl, 10)) {
            (Some(c), _, _) => sub(c.target, c.pos),
            (None, Some(e), Some(h)) => sub(e, h),
            _ => read_v3(g, pl + DIR_MAT + 32),
        };
        if fp {
            if let Some(c) = cam {
                return World::new(c.pos, fwd, u);
            }
        }
        let eyes = eyes?;
        let w = World::new(eyes, fwd, u)?;
        let head = inp.head.map_or([0.0; 3], |h| h.pos);
        World::new(sub(eyes, scale(w.dir(head), u)), fwd, u)
    }

    // ----- sword -----

    /// The blade's capsule in the world and the grip frame for the drawn
    /// sword, from the right hand: (p0, p1, mount rotation for the weapon).
    fn blade(g: &mut dyn Guest, pl: u32, w: &World, hand: &Pose, roll: f32) -> Option<(V3, V3, M3, f32)> {
        let wep = g.read_u32(pl + WEAPON_RH);
        if wep == 0 || g.read_i32(wep + WEP_HIT) <= 0 {
            return None;
        }
        let hw = g.read_u32(wep + WEP_HIT + 4);
        if hw == 0 {
            return None;
        }
        let pp = |g: &mut dyn Guest, a: u32| {
            let p = g.read_u32(a);
            if p == 0 { [0.0; 3] } else { read_v3(g, p) }
        };
        let (p0, p1) = (pp(g, hw + HW_P0), pp(g, hw + HW_P1));
        let axis = norm(sub(p1, p0))?;
        let (s0, s1) = (dot(p0, axis), dot(p1, axis));
        let grip = w.point(hand.pos);
        let r = w.rot(hand.rot);
        // The blade leaves the fist along the grip's -Z; the flat faces
        // the palm (x), turned by `roll`.
        let blade = scale(r[2], -1.0);
        let (sn, cs) = roll.to_radians().sin_cos();
        let side = add(scale(r[0], cs), scale(r[1], sn));
        let world_frame = frame_from(blade, side)?;
        let local_frame = frame_from(axis, if axis[0].abs() < 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] })?;
        // Weapon rows: local -> world taking the local frame onto the world one.
        let wep_rot = m3_mul(&m3_t(&local_frame), &world_frame);
        let tip_len = s1.abs().max(s0.abs());
        Some((add(grip, scale(blade, s0)), add(grip, scale(blade, s1)), wep_rot, tip_len))
    }

    fn queued(g: &mut dyn Guest, man: u32, hit: u32) -> bool {
        let n = (g.read_i8(man) as i32).clamp(0, 64) as u32;
        (0..n).any(|i| g.read_u32(HIT_QUE + i * 8) == hit)
    }

    fn sword_before_check(&mut self, cx: &mut HookCx<'_>, man: u32) {
        self.drive = Drive::default();
        let Some(inp) = self.input.filter(|_| self.sh.sword()) else {
            self.prev_tip = None;
            self.prev_blade = None;
            self.swinging = false;
            return;
        };
        let Some(hand) = inp.hands[1] else { return };
        let Some(pl) = player(cx.guest()) else { return };
        let Some(w) = self.world(cx, pl, &inp) else { return };
        let roll = f32::from_bits(self.sh.0.roll_bits.load(Ordering::Relaxed));
        let g = cx.guest();
        let Some((b0, b1, _, tip_len)) = Self::blade(g, pl, &w, &hand, roll) else {
            self.prev_blade = None;
            return;
        };
        // Tip speed in the play space (the body's own run does not swing).
        let tip = add(hand.pos, scale(qrot(hand.rot, [0.0, 0.0, -1.0]), tip_len / w.units));
        let speed = self.prev_tip.map_or(0.0, |p| len(sub(tip, p)) * 60.0);
        self.prev_tip = Some(tip);
        if !self.swinging && speed > SWING_ON {
            self.swinging = true;
            self.swing_hits.clear();
            self.log(format!("t{} swing {speed:.1} m/s", self.tick));
        } else if self.swinging && speed < SWING_OFF {
            self.swinging = false;
        }
        let (o0, o1) = self.prev_blade.unwrap_or((b0, b1));
        self.prev_blade = Some((b0, b1));
        let wep = g.read_u32(pl + WEAPON_RH);
        let hit = wep + WEP_HIT;
        let hw = g.read_u32(hit + 4);
        // Before the move below: the weapon sits on the mount (joint 19).
        let wm = g.read_u32(pl + WMAT);
        let wwm = g.read_u32(wep + WMAT);
        if wm != 0 && wwm != 0 && self.turn.is_none_or(|t| t.0 != wep) {
            let (mount, wmat) = (read_mat(g, wm + 19 * 64), read_mat(g, wwm));
            if close_to(mount.t, wmat.t, 0.5) {
                self.turn = Some((wep, m3_mul(&split_scale(&wmat.r).0, &m3_t(&split_scale(&mount.r).0))));
            }
        }
        let by_game = Self::queued(g, man, hit) && g.read_u8(hw + HW_BE) != 0;
        if by_game {
            let b = read_blow(g, hw);
            if b.damage > 0 {
                self.template = Some(b);
            }
        } else if self.swinging {
            let restore = (g.read_u8(hw + HW_BE), read_blow(g, hw), g.read_i8(hw + HW_AXES), g.read_i8(hw + HW_TIMES));
            g.write_u8(hw + HW_BE, 1);
            let _ = g.call(HIT_ENTRY, &[man as u64, hit as u64], &[]);
            if !Self::queued(g, man, hit) {
                g.write_u8(hw + HW_BE, restore.0);
                return;
            }
            let k = blow_scale(speed);
            write_blow(g, hw, &scaled(&self.template.unwrap_or(LIGHT_SLASH), k));
            g.write_u8(hw + HW_AXES, 3);
            g.write_u8(hw + HW_TIMES, 4);
            self.drive.restore = Some(restore);
        } else {
            return;
        }
        write_v3(g, hw + HW_WORLD0, b0);
        write_v3(g, hw + HW_WORLD1, b1);
        write_v3(g, hw + HW_OLD0, o0);
        write_v3(g, hw + HW_OLD1, o1);
        self.drive.work = hw;
    }

    fn sword_after_check(&mut self, cx: &mut HookCx<'_>) {
        if let Some((be, blow, axes, times)) = self.drive.restore.take() {
            let g = cx.guest();
            let hw = self.drive.work;
            g.write_u8(hw + HW_BE, be);
            write_blow(g, hw, &blow);
            g.write_u8(hw + HW_AXES, axes as u8);
            g.write_u8(hw + HW_TIMES, times as u8);
        }
        self.drive.work = 0;
    }

    /// The other side's parent if this pair is the driven blade against it.
    fn pair_target(&self, cx: &mut HookCx<'_>, call: &Call) -> Option<u32> {
        if self.drive.work == 0 {
            return None;
        }
        let g = cx.guest();
        let qm = call.int.get(1).copied()? as u32;
        let qs = call.int.get(2).copied()? as u32;
        let (wm, ws) = (g.read_u32(qm + 4), g.read_u32(qs + 4));
        let other = if wm == self.drive.work {
            ws
        } else if ws == self.drive.work {
            wm
        } else {
            return None;
        };
        Some(g.read_u32(other + HW_PARENT))
    }

    // ----- arms -----

    fn arms(&mut self, cx: &mut HookCx<'_>, pl: u32) {
        if self.sh.hands_only() {
            return self.hands(cx, pl);
        }
        let Some(inp) = self.input.filter(|_| self.sh.sword()) else { return };
        let Some(w) = self.world(cx, pl, &inp) else { return };
        let roll = f32::from_bits(self.sh.0.roll_bits.load(Ordering::Relaxed));
        let g = cx.guest();
        if !agrippa(g, pl) {
            return;
        }
        let (wm, wn) = (g.read_u32(pl + WMAT), g.read_u32(pl + WNMAT));
        if wm == 0 || wn == 0 {
            return;
        }
        for (side, arm) in [(0usize, LEFT_ARM), (1, RIGHT_ARM)] {
            let Some(hand) = inp.hands[side] else { continue };
            let goal = if side == 1 {
                let wep = g.read_u32(pl + WEAPON_RH);
                match (Self::blade(g, pl, &w, &hand, roll), self.turn) {
                    // The weapon sits on the mount with a fixed turn:
                    // mount = turn^-1 x weapon.
                    (Some((_, _, wep_rot, _)), Some((tw, turn))) if wep != 0 && tw == wep => {
                        ArmGoal { at: w.point(hand.pos), rot: Some(m3_mul(&m3_t(&turn), &wep_rot)) }
                    }
                    _ => ArmGoal { at: w.point(hand.pos), rot: None },
                }
            } else {
                ArmGoal { at: w.point(hand.pos), rot: None }
            };
            let cur: [Mat; 4] = arm.joints.map(|j| read_mat(g, wm + j * 64));
            let Some(new) = solve_arm(&cur, &goal) else { continue };
            for (k, &j) in arm.joints.iter().enumerate() {
                // Wn = Off W: Wn' = Wn W^-1 W'.
                let Some(inv) = mat_inv(&cur[k]) else { continue };
                let n = read_mat(g, wn + j * 64);
                write_mat(g, wn + j * 64, &mat_mul(&mat_mul(&n, &inv), &new[k]));
                write_mat(g, wm + j * 64, &new[k]);
            }
        }
    }

    /// Hands only: each wrist goes where its controller is (no reach
    /// limit), and every other joint is shrunk to a point on the line
    /// between the hands, so the body, head and upper arms vanish and the
    /// forearms taper into the wrists. Weapon and shield ride the mounts.
    fn hands(&mut self, cx: &mut HookCx<'_>, pl: u32) {
        let Some(inp) = self.input else { return };
        let Some(w) = self.world(cx, pl, &inp) else { return };
        let roll = f32::from_bits(self.sh.0.roll_bits.load(Ordering::Relaxed));
        let g = cx.guest();
        if !agrippa(g, pl) {
            return;
        }
        let (wm, wn) = (g.read_u32(pl + WMAT), g.read_u32(pl + WNMAT));
        if wm == 0 || wn == 0 {
            return;
        }
        let mut placed = [[0.0f32; 3]; 2];
        for (side, arm) in [(0usize, LEFT_ARM), (1, RIGHT_ARM)] {
            let [_, _, wj, mj] = arm.joints;
            let (cw, cm) = (read_mat(g, wm + wj * 64), read_mat(g, wm + mj * 64));
            placed[side] = cw.t;
            let Some(hand) = inp.hands[side] else { continue };
            let wep = g.read_u32(pl + WEAPON_RH);
            let held = match (side, Self::blade(g, pl, &w, &hand, roll), self.turn) {
                // The right hand holds the sword so the drawn blade lies
                // along the controller, as the hits use it.
                (1, Some((_, _, wep_rot, _)), Some((tw, turn))) if wep != 0 && tw == wep => Some(m3_mul(&m3_t(&turn), &wep_rot)),
                _ => None,
            };
            let rot = held.unwrap_or_else(|| hand_rot(&w.rot(hand.rot), side));
            // Mount (fist) at the controller, keeping the joint's scale.
            let (_, sc) = split_scale(&cm.r);
            let mount = Mat { r: std::array::from_fn(|i| scale(rot[i], sc[i])), t: w.point(hand.pos) };
            // The wrist keeps its offset to the mount.
            let Some(local_inv) = mat_inv(&cw).and_then(|i| mat_inv(&mat_mul(&cm, &i))) else { continue };
            let new_w = mat_mul(&local_inv, &mount);
            for (j, cur, new) in [(wj, cw, new_w), (mj, cm, mount)] {
                let Some(inv) = mat_inv(&cur) else { continue };
                let n = read_mat(g, wn + j * 64);
                write_mat(g, wn + j * 64, &mat_mul(&mat_mul(&n, &inv), &new));
                write_mat(g, wm + j * 64, &new);
            }
            placed[side] = new_w.t;
        }
        self.log(format!("hands L {:?} R {:?}", placed[0], placed[1]));
        // All on one line, so no hidden triangle keeps any area.
        let wrist = [placed[0], placed[1], scale(add(placed[0], placed[1]), 0.5)];
        let n = g.read_u16(pl + JNT_NUM) as u32;
        for j in 0..n {
            let at = match j {
                14 | 19 | 18 | 20 => continue,
                11..=13 => wrist[1],
                15..=17 => wrist[0],
                _ => wrist[2],
            };
            write_mat(g, wn + j * 64, &Mat { r: [[0.0; 3]; 3], t: at });
        }
    }

    // ----- props -----

    /// The floor under `at` (`None`: no floor there, outside the stage).
    fn floor_y(g: &mut dyn Guest, at: V3) -> Option<f32> {
        write_v3(g, SCRATCH, [at[0], at[1] + 60.0, at[2]]);
        g.write_u32(SCRATCH + 12, 1f32.to_bits());
        let hit = g.call(FLOOR_CHECK, &[FLOOR_MAN as u64, SCRATCH as u64, (SCRATCH + 0x10) as u64, (SCRATCH + 0x20) as u64], &[]).0 as i32;
        let y = f32::from_bits(g.read_u32(SCRATCH + 0x14));
        (hit != 0 && y.is_finite()).then_some(y)
    }

    fn take(g: &mut dyn Guest, obj: u32) -> Saved {
        let attr = g.read_u32(obj + MODEL);
        let s = Saved {
            status: g.read_i8(obj + WEP_STATUS),
            rno: g.read_u32(obj + 0x14),
            dir: [g.read_u16(obj + DIR_Y - 2), g.read_u16(obj + DIR_Y), g.read_u16(obj + DIR_Y + 2)],
            attr,
        };
        g.write_u32(obj + MODEL, attr | 0x8000);
        s
    }

    fn put_rot(g: &mut dyn Guest, obj: u32, r: &M3) {
        for (i, row) in r.iter().enumerate() {
            write_v3(g, obj + DIR_MAT + 16 * i as u32, *row);
            g.write_u32(obj + DIR_MAT + 16 * i as u32 + 12, 0);
        }
    }

    /// Hands the prop back to the game, lying where it is.
    fn give_back(g: &mut dyn Guest, obj: u32, rot: &M3, s: &Saved) {
        restore_attr(g, obj, s.attr);
        // Keep the heading it landed with; lie as it lay before.
        let yaw = rot[2][0].atan2(rot[2][2]);
        let units = ((yaw / std::f32::consts::TAU * 4096.0).round() as i32 & 0xfff) as u16;
        g.write_u16(obj + DIR_Y - 2, s.dir[0]);
        g.write_u16(obj + DIR_Y, units);
        g.write_u16(obj + DIR_Y + 2, s.dir[2]);
        if matches!(s.status, 0 | 1) {
            g.write_u8(obj + WEP_STATUS, s.status as u8);
            g.write_u32(obj + 0x14, s.rno);
        } else {
            g.write_u8(obj + WEP_STATUS, 0);
            g.write_u8(obj + 0x15, 0);
        }
    }

    fn controlled(&self, obj: u32) -> bool {
        self.held.iter().flatten().any(|h| h.obj == obj) || self.flying.iter().any(|f| f.obj == obj)
    }

    /// Loose props: `classWORK_MAN` list 4 works nobody holds.
    fn loose(g: &mut dyn Guest, pl: u32) -> Vec<u32> {
        let mut out = Vec::new();
        let mut n = g.read_u32(WORK_MAN + 4 * 4);
        let mut guard = 0;
        while n != 0 && guard < 512 {
            let w = g.read_u32(n + 4);
            if w != 0
                && g.read_u8(w) & 1 != 0
                && g.read_u32(w + WEP_OWNER) == 0
                && w != g.read_u32(pl + WEAPON_RH)
                && w != g.read_u32(pl + WEAPON_LH)
                && matches!(g.read_i8(w + WEP_STATUS), 0 | 1 | 4 | 5 | 6 | 10)
            {
                out.push(w);
            }
            n = g.read_u32(n);
            guard += 1;
        }
        out
    }

    /// The props in the hands and in the air, and where each is.
    fn props_at(&self, g: &mut dyn Guest) -> Vec<(u32, Mat4)> {
        let objs = self.held.iter().flatten().map(|h| h.obj).chain(self.flying.iter().map(|f| f.obj));
        objs.map(|o| (o, prop_mat(g, o))).collect()
    }

    /// `props_step`, noting where it takes the props. The game drew them
    /// earlier in this step, where the last one left them.
    fn props_moved(&mut self, cx: &mut HookCx<'_>) {
        let mut was = self.props_at(cx.guest());
        self.props_step(cx);
        let now = self.props_at(cx.guest());
        // One just taken was drawn where it lay.
        let new: Vec<_> = now.into_iter().filter(|n| was.iter().all(|w| w.0 != n.0)).collect();
        was.extend(new);
        let g = cx.guest();
        let moved: Vec<_> = was.into_iter().map(|(o, w)| (o, w, prop_mat(g, o))).collect();
        cx.with_machine(|mut m| {
            m.live_props = moved;
            (m, ())
        });
    }

    fn props_step(&mut self, cx: &mut HookCx<'_>) {
        let inp = self.input.filter(|_| self.sh.props());
        let pl = player(cx.guest());
        let world = match (inp, pl) {
            (Some(i), Some(p)) => self.world(cx, p, &i),
            _ => None,
        };
        let g = cx.guest();
        for side in 0..2 {
            let pose = inp.and_then(|i| i.hands[side]);
            let grip = inp.map_or(0.0, |i| i.grip[side]);
            let (Some(w), Some(pose), Some(pl)) = (world, pose, pl) else {
                // Hands gone: whatever they held drops.
                if let Some(h) = self.held[side].take() {
                    let rot = [read_v3(g, h.obj + DIR_MAT), read_v3(g, h.obj + DIR_MAT + 16), read_v3(g, h.obj + DIR_MAT + 32)];
                    self.flying.push(Flying { obj: h.obj, vel: [0.0; 3], spin: IDENT, rot, saved: h.saved, ticks: 0 });
                }
                self.hand_hist[side].clear();
                self.sh.0.holding[side].store(false, Ordering::Relaxed);
                continue;
            };
            let at = w.point(pose.pos);
            let r = w.rot(pose.rot);
            let hist = &mut self.hand_hist[side];
            hist.push_back(at);
            while hist.len() > 4 {
                hist.pop_front();
            }
            if let Some(h) = self.held[side] {
                if g.read_u32(h.obj + WEP_OWNER) != 0 || g.read_u8(h.obj) & 1 == 0 {
                    // The game took it (picked up, freed).
                    self.held[side] = None;
                    restore_attr(g, h.obj, h.saved.attr);
                } else if grip < LET_GO {
                    // The hand's speed over the last ticks it still held
                    // on (not this one: a hand opening jerks).
                    let hist = &self.hand_hist[side];
                    let n = hist.len().saturating_sub(1);
                    let mut vel = if n >= 2 { scale(sub(hist[n - 1], hist[0]), THROW_BOOST / (n - 1) as f32) } else { [0.0; 3] };
                    let cap = MAX_THROW * w.units / 60.0;
                    if len(vel) > cap {
                        vel = scale(vel, cap / len(vel));
                    }
                    let rot = m3_mul(&h.rot, &r);
                    let speed = len(vel) * 60.0 / w.units;
                    let axis = norm(cross(vel, w.up)).unwrap_or(w.right);
                    let spin = rot_about(axis, (speed * 0.04).min(0.35));
                    self.flying.push(Flying { obj: h.obj, vel, spin, rot, saved: h.saved, ticks: 0 });
                    self.held[side] = None;
                    self.log(format!("t{} throw {:x} at {speed:.1} m/s", self.tick, h.obj));
                } else {
                    write_v3(g, h.obj + POS, add(at, vm(h.off, &r)));
                    Self::put_rot(g, h.obj, &m3_mul(&h.rot, &r));
                }
            } else if grip > GRAB && self.grip_was[side] <= GRAB {
                let reach = REACH * w.units;
                let best = Self::loose(g, pl)
                    .into_iter()
                    .filter(|&o| !self.held.iter().flatten().any(|h| h.obj == o))
                    .map(|o| {
                        let p = add(read_v3(g, o + POS), [0.0, 8.0, 0.0]);
                        (o, len(sub(p, at)))
                    })
                    .filter(|&(_, d)| d < reach)
                    .min_by(|a, b| a.1.total_cmp(&b.1));
                if let Some((obj, _)) = best {
                    let saved = match self.flying.iter().position(|f| f.obj == obj) {
                        Some(i) => self.flying.remove(i).saved,
                        None => Self::take(g, obj),
                    };
                    let p = read_v3(g, obj + POS);
                    let orot = [read_v3(g, obj + DIR_MAT), read_v3(g, obj + DIR_MAT + 16), read_v3(g, obj + DIR_MAT + 32)];
                    let rt = m3_t(&r);
                    self.held[side] = Some(Held { obj, off: vm(sub(p, at), &rt), rot: m3_mul(&orot, &rt), saved });
                    self.sh.0.grabs.fetch_add(1, Ordering::Relaxed);
                    self.log(format!("t{} grab {obj:x} hand {side}", self.tick));
                }
            }
            self.grip_was[side] = grip;
            self.sh.0.holding[side].store(self.held[side].is_some(), Ordering::Relaxed);
        }
        self.fly(g, world, pl);
    }

    /// One tick of the thrown props' flight.
    fn fly(&mut self, g: &mut dyn Guest, world: Option<World>, pl: Option<u32>) {
        let gravity = 9.8 * world.map_or(100.0, |w| w.units) / 3600.0;
        let ground = pl.map(|p| read_v3(g, p + POS)[1]).unwrap_or(0.0);
        let mut done = Vec::new();
        for (i, f) in self.flying.iter_mut().enumerate() {
            if g.read_u32(f.obj + WEP_OWNER) != 0 || g.read_u8(f.obj) & 1 == 0 {
                done.push((i, false));
                continue;
            }
            f.ticks += 1;
            f.vel[1] -= gravity;
            let was = read_v3(g, f.obj + POS);
            let mut p = add(was, f.vel);
            let floor = match Self::floor_y(g, p) {
                Some(y) => y,
                None => {
                    // No floor ahead: a wall or the stage's edge. Bounce
                    // back off it (props stay in the play area).
                    f.vel = [-f.vel[0] * 0.4, f.vel[1], -f.vel[2] * 0.4];
                    p = [was[0], p[1], was[2]];
                    Self::floor_y(g, p).unwrap_or(ground)
                }
            };
            if p[1] <= floor {
                p[1] = floor;
                if f.vel[1].abs() > gravity * 6.0 {
                    f.vel = [f.vel[0] * 0.55, -f.vel[1] * 0.3, f.vel[2] * 0.55];
                    // The tumble slows with each bounce.
                    f.spin = slerp_ident(&f.spin, 0.5);
                } else {
                    done.push((i, true));
                }
            }
            if f.ticks > 600 {
                p[1] = floor;
                done.push((i, true));
            }
            f.rot = m3_mul(&f.rot, &f.spin);
            write_v3(g, f.obj + POS, p);
            Self::put_rot(g, f.obj, &f.rot);
        }
        for (i, landed) in done.into_iter().rev() {
            let f = self.flying.remove(i);
            if landed {
                Self::give_back(g, f.obj, &f.rot, &f.saved);
                self.log(format!("t{} landed {:x}", self.tick, f.obj));
            } else {
                restore_attr(g, f.obj, f.saved.attr);
            }
        }
    }
}

/// Puts the model's "rotation from `mDir_mat`" bit back as it was.
fn restore_attr(g: &mut dyn Guest, obj: u32, saved: u32) {
    let a = g.read_u32(obj + MODEL);
    g.write_u32(obj + MODEL, (a & !0x8000) | (saved & 0x8000));
}

const IDENT: M3 = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

/// A turn of `a` radians about the unit `axis` (row convention).
fn rot_about(axis: V3, a: f32) -> M3 {
    let p = if axis[0].abs() < 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
    let Some(u) = norm(sub(p, scale(axis, dot(p, axis)))) else { return IDENT };
    let (s, c) = a.sin_cos();
    rot_between(u, add(scale(u, c), scale(cross(axis, u), s)))
}

/// Half way (or `t` of the way) from a turn back to none: a simple damping
/// of a small per-tick spin.
fn slerp_ident(r: &M3, t: f32) -> M3 {
    let m: M3 = std::array::from_fn(|i| std::array::from_fn(|j| IDENT[i][j] * (1.0 - t) + r[i][j] * t));
    match frame_from(m[2], m[0]) {
        Some(f) => f,
        None => IDENT,
    }
}

impl PhysHook {
    /// In a trial, before the players move: the props in the hands go where
    /// the hands are by now, thrown ones fly on. Nothing is picked up, let
    /// go or hit: that waits for the next step.
    fn props_ahead(&mut self, cx: &mut HookCx<'_>) {
        if self.held.iter().all(Option::is_none) && self.flying.is_empty() {
            return;
        }
        let pl = player(cx.guest());
        let world = match (self.input.filter(|_| self.sh.props()), pl) {
            (Some(i), Some(p)) => self.world(cx, p, &i).map(|w| (w, i)),
            _ => None,
        };
        let g = cx.guest();
        if let Some((w, inp)) = world {
            for side in 0..2 {
                let (Some(h), Some(hand)) = (self.held[side], inp.hands[side]) else { continue };
                if g.read_u32(h.obj + WEP_OWNER) != 0 || g.read_u8(h.obj) & 1 == 0 {
                    continue;
                }
                let r = w.rot(hand.rot);
                write_v3(g, h.obj + POS, add(w.point(hand.pos), vm(h.off, &r)));
                Self::put_rot(g, h.obj, &m3_mul(&h.rot, &r));
            }
        }
        self.fly(g, world.map(|w| w.0), pl);
    }
}

impl CallHook for PhysHook {
    fn name(&self) -> &str {
        "vr physical"
    }

    /// Arms, sword and props follow the hands at the headset's rate.
    fn trial(&self) -> bool {
        true
    }

    /// No hands, and nothing in them or in the air.
    fn resting(&self) -> bool {
        self.input.is_none() && self.held.iter().all(Option::is_none) && self.flying.is_empty() && self.widened.is_none()
    }

    fn trial_begin(&mut self) {
        self.trial = Some(Box::new(Kept { input: self.input, widened: self.widened, flying: self.flying.clone() }));
        // The newest hands, unless the last step had none (they went
        // stale, and the step let everything go).
        if self.input.is_some() {
            if let (_, Some(i)) = *self.sh.0.input.lock().unwrap_or_else(|e| e.into_inner()) {
                self.input = Some(i);
            }
        }
    }

    fn trial_end(&mut self) {
        if let Some(k) = self.trial.take() {
            (self.input, self.widened, self.flying) = (k.input, k.widened, k.flying);
        }
    }

    fn addrs(&self) -> Vec<u32> {
        let mut v = vec![HIT_CHECK, HIT_CHECK_MAIN, UPDATE_MATRIX, PLAYER_MOVE];
        v.extend_from_slice(&WEAPON_STATES);
        v
    }

    fn before(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
        let a0 = call.int.first().copied().unwrap_or(0) as u32;
        match call.addr {
            PLAYER_MOVE => {
                if self.trial.is_some() {
                    // Their places wait for the player's new one, below.
                    let props: Vec<u32> = self.props_at(cx.guest()).into_iter().map(|p| p.0).collect();
                    self.ahead = !props.is_empty();
                    cx.with_machine(|mut m| {
                        m.live_weapons.extend(props);
                        (m, ())
                    });
                }
            }
            // (A whole step as a trial, in tests, hits nothing with the
            // real blade.)
            HIT_CHECK | HIT_CHECK_MAIN if self.trial.is_some() => {}
            HIT_CHECK => {
                if let Some((model, r)) = self.widened.take() {
                    cx.guest().write_u32(model + CENTER_R, r);
                }
                self.tick += 1;
                self.refresh();
                if self.input.is_none() && self.held.iter().all(Option::is_none) && self.flying.is_empty() {
                    self.prev_tip = None;
                    self.prev_blade = None;
                    self.swinging = false;
                    for s in 0..2 {
                        self.sh.0.holding[s].store(false, Ordering::Relaxed);
                        self.grip_was[s] = 0.0;
                    }
                    return;
                }
                let w = match (self.input, player(cx.guest())) {
                    (Some(i), Some(pl)) => self.world(cx, pl, &i),
                    _ => None,
                };
                *self.sh.0.world.lock().unwrap_or_else(|e| e.into_inner()) = w;
                self.props_moved(cx);
                self.sword_before_check(cx, a0);
            }
            HIT_CHECK_MAIN => {
                if let Some(t) = self.pair_target(cx, call) {
                    if self.swing_hits.contains(&t) {
                        call.ret = Some((0, sor_ps2::Ps2F32::ZERO));
                    }
                }
            }
            _ => {
                // A prop in a hand or in the air: its own state is skipped.
                if WEAPON_STATES.contains(&call.addr) && self.controlled(a0) {
                    if self.trial.is_some() && std::mem::take(&mut self.ahead) {
                        self.props_ahead(cx);
                    }
                    call.ret = Some((0, sor_ps2::Ps2F32::ZERO));
                }
            }
        }
    }

    fn after(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
        match call.addr {
            PLAYER_MOVE => {}
            HIT_CHECK | HIT_CHECK_MAIN if self.trial.is_some() => {}
            HIT_CHECK => self.sword_after_check(cx),
            // The player's joints are posed: arms and hands go to the
            // controllers before anything draws or rides on them.
            UPDATE_MATRIX => {
                let a0 = call.int.first().copied().unwrap_or(0) as u32;
                if self.input.is_some() {
                    if let Some(pl) = player(cx.guest()) {
                        if a0 == pl + MODEL && (self.sh.sword() || self.sh.hands_only()) {
                            self.arms(cx, pl);
                            // Drawn this frame even when the eye is inside
                            // the body's sphere; put back at the next
                            // hit_check, after every draw of the frame.
                            let g = cx.guest();
                            if self.widened.is_none() && agrippa(g, pl) {
                                let r = g.read_u32(a0 + CENTER_R);
                                self.widened = Some((a0, r));
                                g.write_u32(a0 + CENTER_R, f32::from_bits(r).max(WIDE_CLIP).to_bits());
                            }
                        }
                    }
                }
            }
            HIT_CHECK_MAIN => {
                if call.ret.is_some_and(|r| r.0 as i32 != 0) {
                    if let Some(t) = self.pair_target(cx, call) {
                        if !self.swing_hits.contains(&t) {
                            self.swing_hits.push(t);
                            // A buzz for bodies, not for the props the
                            // blade brushes (group 9: things to pick up).
                            let (qm, qs) = (call.int[1] as u32, call.int[2] as u32);
                            let g = cx.guest();
                            let other = if g.read_u32(qm + 4) == self.drive.work { g.read_u32(qs + 4) } else { g.read_u32(qm + 4) };
                            if g.read_u8(other + 2) != 9 {
                                self.sh.0.hits.fetch_add(1, Ordering::Relaxed);
                            }
                            self.log(format!("t{} blade hit {t:x}", self.tick));
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: V3, b: V3, eps: f32) -> bool {
        len(sub(a, b)) < eps
    }

    #[test]
    fn world_map_matches_the_eyes() {
        // Looking along +z: play forward (-z) is world +z, play right is
        // the body's right (forward x up = -x here).
        let w = World::new([10.0, 150.0, 0.0], [0.0, -0.3, 1.0], 100.0).unwrap();
        assert!(close(w.point([0.0, 0.0, -1.0]), [10.0, 150.0, 100.0], 1e-3));
        assert!(close(w.point([1.0, 0.0, 0.0]), [-90.0, 150.0, 0.0], 1e-3));
        assert!(close(w.point([0.0, 0.5, 0.0]), [10.0, 200.0, 0.0], 1e-3));
        // A quarter turn left about y (play): -z goes to -x (play), which
        // is the body's left.
        let s = std::f32::consts::FRAC_1_SQRT_2;
        let q = [0.0, s, 0.0, s];
        let f = qrot(q, [0.0, 0.0, -1.0]);
        assert!(close(f, [-1.0, 0.0, 0.0], 1e-5));
        let r = w.rot(q);
        assert!(close(scale(r[2], -1.0), w.dir([-1.0, 0.0, 0.0]), 1e-5));
    }

    #[test]
    fn rotations() {
        let q = rot_between([1.0, 0.0, 0.0], [0.0, 0.0, 1.0]);
        assert!(close(vm([1.0, 0.0, 0.0], &q), [0.0, 0.0, 1.0], 1e-5));
        let q = rot_between([0.0, 1.0, 0.0], [0.0, -1.0, 0.0]);
        assert!(close(vm([0.0, 1.0, 0.0], &q), [0.0, -1.0, 0.0], 1e-5));
        let r = rot_about([0.0, 1.0, 0.0], 0.3);
        let v = vm([1.0, 0.0, 0.0], &r);
        assert!((len(v) - 1.0).abs() < 1e-5 && (v[1]).abs() < 1e-5 && (dot(v, [1.0, 0.0, 0.0]) - 0.3f32.cos()).abs() < 1e-4);
        let m = Mat { r: [[0.0, 2.0, 0.0], [-2.0, 0.0, 0.0], [0.0, 0.0, 2.0]], t: [1.0, 2.0, 3.0] };
        let i = mat_inv(&m).unwrap();
        let id = mat_mul(&m, &i);
        assert!(close(id.t, [0.0; 3], 1e-5) && close(id.r[0], [1.0, 0.0, 0.0], 1e-5));
    }

    fn arm() -> [Mat; 4] {
        // Shoulder at the origin, arm hanging down: elbow 28 below,
        // wrist 19 more, the mount 6 further along the hand.
        let r = IDENT;
        [
            Mat { r, t: [0.0, 0.0, 0.0] },
            Mat { r, t: [0.0, -28.0, 2.0] },
            Mat { r, t: [0.0, -47.0, 0.0] },
            Mat { r, t: [0.0, -53.0, 1.0] },
        ]
    }

    #[test]
    fn ik_reaches_and_keeps_bones() {
        let a = arm();
        let goal = ArmGoal { at: [20.0, -10.0, 30.0], rot: Some(rot_between([0.0, 0.0, 1.0], [1.0, 0.0, 0.0])) };
        let n = solve_arm(&a, &goal).unwrap();
        assert!(close(n[3].t, goal.at, 0.05), "mount {:?}", n[3].t);
        assert!((len(sub(n[1].t, n[0].t)) - len(sub(a[1].t, a[0].t))).abs() < 0.05);
        assert!((len(sub(n[2].t, n[1].t)) - len(sub(a[2].t, a[1].t))).abs() < 0.05);
        // The mount's z axis turned to world x.
        assert!(close(n[3].r[2], [1.0, 0.0, 0.0], 1e-4));
        // Out of reach: the arm stretches toward it, bones kept.
        let far = ArmGoal { at: [0.0, 0.0, 500.0], rot: None };
        let n = solve_arm(&a, &far).unwrap();
        assert!((len(sub(n[2].t, n[1].t)) - 19.1).abs() < 0.2 && n[2].t[2] > 40.0);
    }

    #[test]
    fn blow_scales_with_speed() {
        assert_eq!(blow_scale(0.5), 0.5);
        assert!((blow_scale(3.5) - 1.0).abs() < 1e-6);
        assert_eq!(blow_scale(20.0), 1.6);
        let b = scaled(&LIGHT_SLASH, 1.5);
        assert_eq!((b.damage, b.stun, b.attr), (135, 300, LIGHT_SLASH.attr));
    }

    #[test]
    fn hands_turn_with_the_grips() {
        // Grip held level, pointing ahead (-Z), +X right, in a world whose
        // axes are the play space's: right hand fingers (model -x) wrap
        // down (-Y), thumb (model +z) ahead, palm (model -y) to the left.
        let grip: M3 = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let r = hand_rot(&grip, 1);
        assert_eq!(r, [[0.0, 1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, -1.0]]);
        let l = hand_rot(&grip, 0);
        for m in [r, l] {
            let det = dot(m[0], cross(m[1], m[2]));
            assert!((det - 1.0).abs() < 1e-6, "a proper rotation");
        }
        // Mirror images: the same thumb, opposite fingers and palms.
        assert_eq!(l[2], r[2]);
        assert_eq!(l[0], scale(r[0], -1.0));
    }

    #[test]
    fn idle_handle_reports_nothing() {
        let h = Handle::default();
        assert!(!h.sword() && !h.props() && h.hits() == 0 && !h.holding(0) && !h.holding(1));
        h.feed(Some(Input { units_per_metre: 100.0, ..Default::default() }));
        assert_eq!(h.0.input.lock().unwrap().0, 1);
    }
}
