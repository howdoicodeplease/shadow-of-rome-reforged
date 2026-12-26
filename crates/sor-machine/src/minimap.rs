//! Mini map data: the player, the guards near them and each guard's field
//! of view, read from the game's own enemy AI (read only: nothing here
//! writes guest memory, so the game runs exactly as without it).
//!
//! Every enemy and NPC on `classWORK_MAN`'s two character lists
//! (0x4e69e4 / 0x4e69e8) that is a `classEMNPC_EX` has its AI controller
//! at +0xa00 (`mpController_adr`, a `classEM_CONTROLLER` whose
//! `mpCtrl_env_class` +0x640 points back at the enemy). The controller
//! holds what the guard's eyes and ears reach:
//!
//! * `mSight_rad` +0x64c: how far it sees (game units, ~1 cm);
//! * `mSight_ang_y` +0x656: half the width of its view, 4096 = a turn;
//! * `mHearing_rad` +0x650: how far it hears.
//!
//! The game's own test (`classLOCKON_MAN::target_check_sight` 0x173c50,
//! `target_search_sight` 0x175590) sees a target closer than `mSight_rad`
//! within `mSight_ang_y` either side of where the guard's head points
//! (`classEMNPC_CORE::neck_dir_calc` 0x248ce0: the neck joint's forward
//! axis), and closer than 250 units within a quarter turn either side
//! (0x400): a guard notices someone right next to it even off to the side.
//! The distance is measured from the guard's eyes (its neck joint) to the
//! player's feet, and the up/down angle from the guard's feet to the
//! player's feet must stay within `mSight_ang_x` (+0x654; negative = no
//! limit): a guard on a balcony sees the floor below only further out.
//! Unless the controller's `mObstruct_check_mask_flag` (+0xbaf) bit 1 is
//! set, the line from the eyes to one of the player's joints (the one
//! `SIGHT_INFO::mParts_id` names: the hips, ~88 units up standing, lower
//! crouched) must not cross a wall: `Obstruct_check` 0x276c40 with 0x105
//! tests the wall triangles of `classADJ_SCR_MAN` 0x4c8a60 (not those
//! marked see-through, attr 2, or 0x2000) and the boxes and cylinders of
//! objects marked 0x2000 (gates, doors: `Obj_cross_check` 0x171110).
//! [`sight_walls`] and [`View::blockers`] give the map the same shapes.
//!
//! A player hiding (`Pl_stealth_check` 0x1b3610) is never seen.
//!
//! Guards that take part in the stealth rules have `mCtrl_attr` (+0x714)
//! bit 0x80 (`classENEMY_MAN::suspicion_check` 0x1d37d0 only counts those):
//! their `mSuspicion_level` (+0x75f) / `mSuspicion_timer` (+0x7c2) fill the
//! game's suspicion gauge and `mAlert_check_flag` (+0x7d0) is set while
//! they are on alert.

use crate::Machine;

/// `classWORK_MAN` character lists (enemies, NPCs).
const LISTS: [u32; 2] = [0x004e_69e4, 0x004e_69e8];
/// Pointer to the player work.
pub const PLAYER: u32 = 0x004e_6e60;
/// `classOBJ_MODEL::mPos` / `mDir_y` / `mpMtx`.
const POS: u32 = 0x90;
const DIR_Y: u32 = 0xb2;
const MTX: u32 = 0xe0;
/// `classOBJ_MODEL::mFlag` bit of a work going away.
const GONE: u8 = 8;
/// `classCHARACTER::mLife`.
const LIFE: u32 = 0x382;
/// `classEMNPC_CORE` fields.
const CTRL_ATTR: u32 = 0x714;
const DIE_FLAG: u32 = 0x71e;
/// `classEMNPC_CORE::mRno1` (+0x15), the routine a character is in: 1
/// normal, 2 damage, 3 die, 5 talk, 6 fall (`damage_start` 0x24a400 sets
/// 2, `damage_quit` 0x24a390 puts 1 back and resumes the guard's AI). A
/// knocked-out guard stays in the damage routine (`Em09_damage_swoon`
/// 0x300810) until it gets up; a dragged, choke-held or limed one too.
/// The game's AI, and with it the sight test, is paused meanwhile.
const ROUTINE: u32 = 0x15;
/// `classEMNPC_CORE::mLive_status`: 0 while alive; set on a kill request
/// (48) and through the dying states (16-33).
const LIVE_STATUS: u32 = 0x74f;
const SUSPICION: u32 = 0x75f;
const SUSPICION_TIMER: u32 = 0x7c2;
const ALERT: u32 = 0x7d0;
/// `classEMNPC_EX::mpController_adr`.
const CONTROLLER: u32 = 0xa00;
/// `classEM_CONTROLLER` fields.
const ENV_TYPE: u32 = 0x63c;
const ENV_CLASS: u32 = 0x640;
const SIGHT_RAD: u32 = 0x64c;
const HEARING_RAD: u32 = 0x650;
const SIGHT_ANG_X: u32 = 0x654;
const SIGHT_ANG_Y: u32 = 0x656;
/// `classEM_CONTROLLER::m648`, the `SIGHT_INFO` (+0x71 `mParts_id`).
const SIGHT_INFO: u32 = 0x648;
const OBSTRUCT_MASK: u32 = 0xbaf;
/// Player part -> joint slot in `EM_RES_INFO` (`target_check_sight`).
const PARTS_SLOT: u32 = 0x004b_0ad0;
const SIGHT_TARGET: u32 = 0x6a0;
/// Resource tables: `0x432c40[mRes_group][mRes_id]` -> `EM_RES_INFO`,
/// whose +0xe is the main neck joint.
const RES_TBL: u32 = 0x0043_2c40;
const RES_NECK: u32 = 0xe;
/// The game's perspective matrix (`Vu0_rot_trans_pers_NClip`), rows of 4.
const PERS: u32 = 0x004d_3930;
/// Screen centre x in GS units the matrix adds (the picture starts at
/// 0x700 and is 512 wide; checked: with 2048 the right column comes out
/// square to the depth column on the ground).
const PERS_CX: f32 = 2048.0;
/// The "right next to it" rule of the game's sight test.
pub const NEAR_RAD: f32 = 250.0;
pub const NEAR_HALF: f32 = std::f32::consts::FRAC_PI_2;
const RAM_END: u32 = 0x0200_0000;
/// Guards further than this from the player are left out.
pub const RANGE: f32 = 6000.0;

/// How aware a guard is of the player.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Awareness {
    Calm,
    /// Suspicion rising (the game's gauge moves).
    Suspicious,
    /// On alert or has the player as its target.
    Alert,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Guard {
    /// Position (x, z) on the ground, game units, and height (y, up).
    pub pos: [f32; 2],
    pub y: f32,
    /// Where the head points: radians, `(sin, cos)` = (x, z) direction.
    pub look: f32,
    /// Sight reach and half the view width (radians).
    pub sight: f32,
    pub half: f32,
    pub hearing: f32,
    pub awareness: Awareness,
    /// Takes part in the stealth rules (suspicion gauge).
    pub stealth: bool,
    /// Can't see right now: knocked out, held in a choke hold, dragged,
    /// blinded by lime, falling or dying. Drawn as a dot without a cone
    /// until the game puts the guard back on its feet.
    pub down: bool,
    /// Eye height (world y): the neck joint the game measures from.
    pub eye: f32,
    /// Up/down limit (radians) from the guard's feet to the player's
    /// feet; negative = none.
    pub pitch: f32,
    /// Whether walls block this guard's view (almost always).
    pub walls: bool,
    /// World height of the player joint this guard looks for.
    pub aim: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct View {
    /// Player position (x, y, z) and facing (radians, like [`Guard::look`]).
    pub player: [f32; 3],
    pub facing: f32,
    /// The camera's forward and right directions on the ground (x, z),
    /// unit length, so the map turns with the view.
    pub fwd: [f32; 2],
    pub right: [f32; 2],
    pub guards: Vec<Guard>,
    /// Objects that block sight now (closed gates, doors), as triangles.
    pub blockers: Vec<Tri>,
    /// The player is hiding: no guard can see them.
    pub hidden: bool,
}

impl View {
    /// Whether any guard follows the stealth rules (Octavianus's missions).
    pub fn stealth(&self) -> bool {
        self.guards.iter().any(|g| g.stealth && g.sight > 0.0)
    }

    /// A ground point (x, z) relative to the player as map offsets: right
    /// and up (up = where the camera looks), game units.
    pub fn to_map(&self, p: [f32; 2]) -> (f32, f32) {
        let d = [p[0] - self.player[0], p[1] - self.player[2]];
        (d[0] * self.right[0] + d[1] * self.right[1], d[0] * self.fwd[0] + d[1] * self.fwd[1])
    }

    /// A direction (radians, game convention) as a map angle: 0 = up,
    /// growing clockwise (towards the right).
    pub fn map_angle(&self, a: f32) -> f32 {
        let (x, z) = (a.sin(), a.cos());
        let r = x * self.right[0] + z * self.right[1];
        let u = x * self.fwd[0] + z * self.fwd[1];
        r.atan2(u)
    }
}

/// 4096-a-turn angle to radians.
pub fn rad(a: i32) -> f32 {
    (a & 0xfff) as f32 * std::f32::consts::TAU / 4096.0
}

/// Main RAM read from the host (every address read here is in it; out of
/// range reads 0).
struct Rd<'a>(&'a [u8]);

impl Rd<'_> {
    fn n<const N: usize>(&self, a: u32) -> [u8; N] {
        let a = (a & (RAM_END - 1)) as usize;
        self.0.get(a..a + N).and_then(|b| b.try_into().ok()).unwrap_or([0; N])
    }
    fn u8(&mut self, a: u32) -> u8 {
        self.n::<1>(a)[0]
    }
    fn i16(&mut self, a: u32) -> i16 {
        i16::from_le_bytes(self.n::<2>(a))
    }
    fn u16(&mut self, a: u32) -> u16 {
        u16::from_le_bytes(self.n::<2>(a))
    }
    fn u32(&mut self, a: u32) -> u32 {
        u32::from_le_bytes(self.n::<4>(a))
    }
    fn f32(&mut self, a: u32) -> f32 {
        f32::from_bits(self.u32(a))
    }
    fn ptr(&mut self, a: u32) -> Option<u32> {
        let p = self.u32(a);
        (p != 0 && p < RAM_END && p % 4 == 0).then_some(p)
    }
}

/// The game is playing an area: no fade, no event or scene change.
pub fn playing(m: &Machine) -> bool {
    let ram = &m.ram.main;
    let fl = u32::from_le_bytes([ram[0x4ea16c], ram[0x4ea16d], ram[0x4ea16e], ram[0x4ea16f]]);
    crate::travel::clean_picture(m) && ram[0x004e_a0d0 + 0x35] == 0 && fl & (0x4000_0000 | 0x0100_0000 | 0x800) == 0
}

/// Camera ground directions from the perspective matrix: forward is the
/// depth (w) column, right the screen-x column less its centre part.
fn camera(r: &mut Rd<'_>) -> Option<([f32; 2], [f32; 2])> {
    let at = |r: &mut Rd<'_>, row: u32, col: u32| r.f32(PERS + 16 * row + 4 * col);
    let f = [at(r, 0, 3), at(r, 2, 3)];
    let rt = [at(r, 0, 0) - PERS_CX * f[0], at(r, 2, 0) - PERS_CX * f[1]];
    let n = |v: [f32; 2]| {
        let l = v[0].hypot(v[1]);
        (l.is_finite() && l > 1e-6).then(|| [v[0] / l, v[1] / l])
    };
    Some((n(f)?, n(rt)?))
}

/// The neck's forward direction (radians), as `neck_dir_calc` works it
/// out; `None` if the tables or the joint look wrong.
fn neck_look(r: &mut Rd<'_>, em: u32) -> Option<f32> {
    let (grp, id) = (r.u8(em + 8) as u32, r.u8(em + 9) as u32);
    let t = r.ptr(RES_TBL + 4 * grp)?;
    let info = r.ptr(t + 4 * id)?;
    let neck = r.u8(info + RES_NECK) as u32;
    if neck >= 128 {
        return None;
    }
    let mtx = r.ptr(em + MTX)?;
    let (x, z) = (r.f32(mtx + neck * 0x40 + 0x20), r.f32(mtx + neck * 0x40 + 0x28));
    (x.is_finite() && z.is_finite() && x.hypot(z) > 1e-6).then(|| x.atan2(z))
}

/// The world position of a character's main neck joint.
fn neck_pos(r: &mut Rd<'_>, em: u32) -> Option<[f32; 3]> {
    let (grp, id) = (r.u8(em + 8) as u32, r.u8(em + 9) as u32);
    let t = r.ptr(RES_TBL + 4 * grp)?;
    let info = r.ptr(t + 4 * id)?;
    let neck = r.u8(info + RES_NECK) as u32;
    if neck >= 128 {
        return None;
    }
    let mtx = r.ptr(em + MTX)?;
    let a = mtx + neck * 0x40 + 0x30;
    Some([r.f32(a), r.f32(a + 4), r.f32(a + 8)])
}

/// World height of the player joint a guard aims its wall test at
/// (`target_check_sight`: part -> `0x4b0ad0` slot -> `EM_RES_INFO` joint;
/// joint 0 for no part).
fn joint_y(r: &mut Rd<'_>, pl: u32, parts: i32) -> Option<f32> {
    let jnt = if parts >= 0 {
        let slot = r.u8(PARTS_SLOT + parts as u32) as i8 as i32 as u32;
        let (grp, id) = (r.u8(pl + 8) as u32, r.u8(pl + 9) as u32);
        let t = r.ptr(RES_TBL + 4 * grp)?;
        let info = r.ptr(t + 4 * id)?;
        r.u8(info.wrapping_add(slot)) as u32
    } else {
        0
    };
    if jnt >= 128 {
        return None;
    }
    let mtx = r.ptr(pl + MTX)?;
    let y = r.f32(mtx + jnt * 0x40 + 0x34);
    y.is_finite().then_some(y)
}

/// Reads the mini map, or `None` when no area is being played (menus,
/// fades, scenes) or there is no player or camera.
pub fn read(m: &mut Machine) -> Option<View> {
    if !playing(m) {
        return None;
    }
    let mut v = read_ram(&m.ram.main)?;
    // F1 Guard sight: the hook hands stealth guards a shorter, narrower
    // view; the cones follow.
    let ram = &m.ram.main;
    let byte = |a: u32| ram.get(a as usize).copied().unwrap_or(0);
    let who = (0..4).fold(0u32, |v, i| v | (byte(PLAYER + i) as u32) << (8 * i));
    let l = match crate::guard_sight::disguised(who, byte) {
        true => crate::guard_sight::Level::Original,
        false => crate::guard_sight::global().get(),
    };
    for g in v.guards.iter_mut().filter(|g| g.stealth && g.sight > 0.0) {
        let half = (g.half * 4096.0 / std::f32::consts::TAU).round() as i32;
        let (r, a) = crate::guard_sight::scale(l, g.sight, half);
        g.sight = r;
        g.half = rad(a);
    }
    Some(v)
}

/// [`read`] from a copy of main RAM (a RAM dump in tests), without the
/// "playing" check.
pub fn read_ram(ram: &[u8]) -> Option<View> {
    let mut r = Rd(ram);
    let pl = r.ptr(PLAYER)?;
    let player = [r.f32(pl + POS), r.f32(pl + POS + 4), r.f32(pl + POS + 8)];
    if !player.iter().all(|v| v.is_finite()) {
        return None;
    }
    let facing = rad(r.i16(pl + DIR_Y) as i32);
    let (fwd, right) = camera(&mut r)?;
    let mut guards = Vec::new();
    for head in LISTS {
        let mut p = r.u32(head);
        let mut n = 0;
        while p != 0 && p < RAM_END && n < 512 {
            n += 1;
            let next = r.u32(p);
            let em = r.u32(p + 4);
            p = next;
            if em == 0 || em >= RAM_END || em == pl {
                continue;
            }
            if r.u8(em) == 0 || r.u8(em) & GONE != 0 || r.i16(em + LIFE) <= 0 || r.u8(em + DIE_FLAG) != 0 {
                continue;
            }
            let Some(ctl) = r.ptr(em + CONTROLLER) else { continue };
            if r.u32(ctl + ENV_CLASS) != em || r.u8(ctl + ENV_TYPE) != 1 {
                continue;
            }
            let sight = r.f32(ctl + SIGHT_RAD);
            let ang = r.i16(ctl + SIGHT_ANG_Y) as i32;
            // Scripts blind a guard with a reach of 1 (or 0): a dot, no cone.
            let (sight, ang) = if sight.is_finite() && sight > 1.0 && sight < 1e5 && ang > 0 { (sight, ang) } else { (0.0, 0) };
            let routine = r.u8(em + ROUTINE);
            let down = matches!(routine, 2 | 3 | 6) || r.u8(em + LIVE_STATUS) != 0;
            let (sight, ang) = if down { (0.0, 0) } else { (sight, ang) };
            let pos = [r.f32(em + POS), r.f32(em + POS + 8)];
            let y = r.f32(em + POS + 4);
            if !pos.iter().all(|v| v.is_finite()) || (pos[0] - player[0]).hypot(pos[1] - player[2]) > RANGE {
                continue;
            }
            let look = neck_look(&mut r, em).unwrap_or_else(|| rad(r.i16(em + DIR_Y) as i32));
            let eye = neck_pos(&mut r, em).map(|p| p[1]).filter(|e| e.is_finite()).unwrap_or(y + 160.0);
            let ax = r.i16(ctl + SIGHT_ANG_X) as i32;
            let pitch = if ax < 0 { -1.0 } else { rad(ax.min(0x400)) };
            let walls = r.u8(ctl + OBSTRUCT_MASK) & 1 == 0;
            let parts = match r.ptr(ctl + SIGHT_INFO) {
                Some(si) => r.u8(si + 0x71) as i8 as i32,
                None => 0,
            };
            let aim = joint_y(&mut r, pl, parts).unwrap_or(player[1] + 88.0);
            let hearing = r.f32(ctl + HEARING_RAD);
            let stealth = r.u32(em + CTRL_ATTR) & 0x80 != 0;
            // (+0x69c is not a sign: scripts park the player there as the
            // one to protect; seen on calm Senate House guards.)
            let targets_pl = r.u32(ctl + SIGHT_TARGET) == pl;
            let awareness = if r.u8(em + ALERT) != 0 || targets_pl {
                Awareness::Alert
            } else if r.u8(em + SUSPICION) as i8 > 0 || r.i16(em + SUSPICION_TIMER) > 0 {
                Awareness::Suspicious
            } else {
                Awareness::Calm
            };
            guards.push(Guard {
                pos,
                y: if y.is_finite() { y } else { player[1] },
                look,
                sight,
                half: rad(ang.min(0x800)),
                hearing: if hearing.is_finite() && hearing > 0.0 && hearing < 1e5 { hearing } else { 0.0 },
                awareness,
                stealth,
                down,
                eye,
                pitch,
                walls,
                aim,
            });
        }
    }
    // `Pl_stealth_check`: hiding (routine 23 with a hide flag).
    let hidden = r.u8(pl + 1) == 0 && r.u8(pl + 2) == 23 && r.u32(pl + 0x20) & 0xb00 != 0;
    Some(View { player, facing, fwd, right, guards, blockers: blockers(&mut r), hidden })
}

/// One collision triangle of the stage: corners (x, y, z; y up) and
/// normal.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tri {
    pub v: [[f32; 3]; 3],
    pub n: [f32; 3],
}

/// The stage's collision (walls and floors) as the game tests movement
/// and sight against it: `classADJ_SCR_MAN` at 0x4c8ad0 (the one
/// `Obstruct_check_near` passes to `Adj_scr_line_check` 0x153d20). Its
/// `mpModel_work_tag` (+0x58) chains `ADJ_SCR_MODEL_WORK`s (+0 poly
/// count, +8 the `ADJ_SCR_PRIM_POLY3` array, +0x18 next) that
/// `new_model_entry` 0x1461c0 fills from the area's SCA data: 0x70 bytes
/// a triangle, normal at +0x30, corners in world space at +0x40 (vec4s).
/// Cube, fence and tetra models the area adds (gates, crates) are on the
/// same chain.
pub const ADJ_SCR_MAN: u32 = 0x004c_8ad0;
const MODEL_TOP: u32 = 0x58;
const POLY_SIZE: u32 = 0x70;
/// `Global` area number.
const AREA_NO: u32 = 0x004b_e2e8;

/// A cheap fingerprint of the loaded collision (area number, the model
/// chain and its triangle counts and a few corners), to tell when to read
/// [`level`] again.
pub fn level_key(ram: &[u8]) -> u64 {
    let mut r = Rd(ram);
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut mix = |v: u32| h = (h ^ v as u64).wrapping_mul(0x0100_0000_01b3);
    mix(r.u16(AREA_NO) as u32);
    for man in [ADJ_SCR_MAN, SIGHT_MAN] {
    let mut w = r.u32(man + MODEL_TOP);
    let mut n = 0;
    while w != 0 && w < RAM_END && n < 256 {
        let (pn, pp) = (r.u32(w), r.u32(w + 8));
        mix(w);
        mix(pn);
        mix(pp);
        if pn > 0 && pp < RAM_END {
            // First and last triangle's first corner (moving gates).
            for i in [0, pn - 1] {
                let a = pp.wrapping_add(i.wrapping_mul(POLY_SIZE)) + 0x40;
                mix(r.u32(a));
                mix(r.u32(a + 8));
            }
        }
        w = r.u32(w + 0x18);
        n += 1;
    }
    }
    h
}

/// Every collision triangle of the stage (read only).
pub fn level(ram: &[u8]) -> Vec<Tri> {
    let mut r = Rd(ram);
    let mut out = Vec::new();
    let mut w = r.u32(ADJ_SCR_MAN + MODEL_TOP);
    let mut n = 0;
    while w != 0 && w < RAM_END && n < 256 {
        let (pn, pp) = (r.u32(w).min(65_536), r.u32(w + 8));
        if pp != 0 && pp < RAM_END {
            for i in 0..pn {
                let a = pp + i * POLY_SIZE;
                let f = |r: &mut Rd<'_>, o: u32| r.f32(a + o);
                let nrm = [f(&mut r, 0x30), f(&mut r, 0x34), f(&mut r, 0x38)];
                let mut v = [[0f32; 3]; 3];
                for (j, c) in v.iter_mut().enumerate() {
                    *c = [f(&mut r, 0x40 + 16 * j as u32), f(&mut r, 0x44 + 16 * j as u32), f(&mut r, 0x48 + 16 * j as u32)];
                }
                if nrm.iter().chain(v.iter().flatten()).all(|x| x.is_finite() && x.abs() < 1e6) {
                    out.push(Tri { v, n: nrm });
                }
            }
        }
        w = r.u32(w + 0x18);
        n += 1;
    }
    out
}

/// `classADJ_SCR_MAN` the guards' wall test uses (`Obstruct_check`).
pub const SIGHT_MAN: u32 = 0x004c_8a60;

/// The triangles that block the guards' view: per model, every grid
/// cell's wall list (`ADJ_SCR_GRID_INDEX`: list +0, wall count +8, at
/// `ADJ_SCR_MODEL_WORK::pIdx` +0xc, `div` x `div` cells), less those with
/// attr (+0x28) 2 (see-through: fences, railings) or 0x2000, as
/// `Adj_scr_line_check` 0x153d20 with options 1|8 picks them.
pub fn sight_walls(ram: &[u8]) -> Vec<Tri> {
    let mut r = Rd(ram);
    let div = (r.i16(SIGHT_MAN + 0x40).max(0) as u32).min(64);
    let mut out = Vec::new();
    let mut w = r.u32(SIGHT_MAN + MODEL_TOP);
    let mut n = 0;
    while w != 0 && w < RAM_END && n < 256 {
        let (pn, pp, idx) = (r.u32(w).min(65_536), r.u32(w + 8), r.u32(w + 0xc));
        if pp != 0 && pp < RAM_END && idx != 0 && idx < RAM_END {
            let mut seen = vec![false; pn as usize];
            for c in 0..div * div {
                let g = idx + c * 0x18;
                let (list, walls) = (r.u32(g), r.u32(g + 8).min(65_536));
                for k in 0..walls {
                    let i = r.u16(list + 2 * k) as u32;
                    if i >= pn || std::mem::replace(&mut seen[i as usize], true) {
                        continue;
                    }
                    let a = pp + i * POLY_SIZE;
                    if r.u32(a + 0x28) & 0x2002 != 0 {
                        continue;
                    }
                    if let Some(t) = tri_at(&mut r, a) {
                        out.push(t);
                    }
                }
            }
        }
        w = r.u32(w + 0x18);
        n += 1;
    }
    out
}

fn tri_at(r: &mut Rd<'_>, a: u32) -> Option<Tri> {
    let f = |r: &mut Rd<'_>, o: u32| r.f32(a + o);
    let nrm = [f(r, 0x30), f(r, 0x34), f(r, 0x38)];
    let mut v = [[0f32; 3]; 3];
    for (j, c) in v.iter_mut().enumerate() {
        *c = [f(r, 0x40 + 16 * j as u32), f(r, 0x44 + 16 * j as u32), f(r, 0x48 + 16 * j as u32)];
    }
    nrm.iter().chain(v.iter().flatten()).all(|x| x.is_finite() && x.abs() < 1e6).then_some(Tri { v, n: nrm })
}

/// Objects that block sight (`Obj_cross_check` 0x171110): every work on
/// `classWORK_MAN`'s object list (0x4e69e0 + 0x20) with `classADJ_OBJ`
/// (+0x280) attr 0x2000 and not 1; each entry (`ADJ_OBJ_WORK`, 0xa0
/// apart) sits at `pMat` x `mOffset_org` (+0x80), turned like `pMat`:
/// attr 2 a box of half size `mSize` (+0x10), else an upright cylinder of
/// radius size x from there up size y. Built as triangles.
fn blockers(r: &mut Rd<'_>) -> Vec<Tri> {
    let mut out = Vec::new();
    let mut p = r.u32(0x004e_69e0 + 0x20);
    let mut n = 0;
    while p != 0 && p < RAM_END && n < 4096 {
        n += 1;
        let om = r.u32(p + 4);
        p = r.u32(p);
        if om == 0 || om >= RAM_END || r.u8(om) == 0 {
            continue;
        }
        let adj = om + 0x280;
        let (entries, attr, mut wk) = (r.u8(adj + 1) as i8, r.u32(adj + 0xc), r.u32(adj + 4));
        if entries <= 0 || wk == 0 || wk >= RAM_END || attr & 1 != 0 || attr & 0x2000 == 0 {
            continue;
        }
        for _ in 0..entries.min(16) {
            let Some(mat) = r.ptr(wk + 4) else { break };
            let m: Vec<f32> = (0..16).map(|i| r.f32(mat + 4 * i)).collect();
            let o = [r.f32(wk + 0x80), r.f32(wk + 0x84), r.f32(wk + 0x88)];
            let size = [r.f32(wk + 0x10), r.f32(wk + 0x14), r.f32(wk + 0x18)];
            wk += 0xa0;
            if m.iter().chain(o.iter()).chain(size.iter()).any(|x| !x.is_finite() || x.abs() > 1e6) {
                continue;
            }
            let axis = |i: usize| [m[4 * i], m[4 * i + 1], m[4 * i + 2]];
            let c = [0, 1, 2].map(|k| o[0] * m[k] + o[1] * m[4 + k] + o[2] * m[8 + k] + m[12 + k]);
            let at = |l: [f32; 3]| [0, 1, 2].map(|k| c[k] + l[0] * axis(0)[k] + l[1] * axis(1)[k] + l[2] * axis(2)[k]);
            let mut quad = |a: [f32; 3], b: [f32; 3], cc: [f32; 3], d: [f32; 3]| {
                out.push(Tri { v: [a, b, cc], n: [0.0; 3] });
                out.push(Tri { v: [a, cc, d], n: [0.0; 3] });
            };
            if attr & 2 != 0 {
                let [x, y, z] = size;
                let k = |sx: f32, sy: f32, sz: f32| at([sx * x, sy * y, sz * z]);
                quad(k(-1., -1., -1.), k(1., -1., -1.), k(1., 1., -1.), k(-1., 1., -1.));
                quad(k(-1., -1., 1.), k(1., -1., 1.), k(1., 1., 1.), k(-1., 1., 1.));
                quad(k(-1., -1., -1.), k(-1., -1., 1.), k(-1., 1., 1.), k(-1., 1., -1.));
                quad(k(1., -1., -1.), k(1., -1., 1.), k(1., 1., 1.), k(1., 1., -1.));
                quad(k(-1., 1., -1.), k(1., 1., -1.), k(1., 1., 1.), k(-1., 1., 1.));
                quad(k(-1., -1., -1.), k(1., -1., -1.), k(1., -1., 1.), k(-1., -1., 1.));
            } else {
                let (rad, h) = (size[0], size[1]);
                for i in 0..12 {
                    let (a0, a1) = (i as f32 * std::f32::consts::TAU / 12.0, (i + 1) as f32 * std::f32::consts::TAU / 12.0);
                    let p = |a: f32, y: f32| at([rad * a.cos(), y, rad * a.sin()]);
                    quad(p(a0, 0.0), p(a1, 0.0), p(a1, h), p(a0, h));
                }
            }
        }
    }
    out
}

/// One line per guard for headless logs.
pub fn describe(v: &View) -> String {
    let mut s = format!(
        "player ({:.0}, {:.0}, {:.0}) facing {:.0} deg, camera fwd ({:.2}, {:.2}) right ({:.2}, {:.2}), {} guards{}\n",
        v.player[0],
        v.player[1],
        v.player[2],
        v.facing.to_degrees(),
        v.fwd[0],
        v.fwd[1],
        v.right[0],
        v.right[1],
        v.guards.len(),
        if v.stealth() { " (stealth)" } else { "" }
    );
    for g in &v.guards {
        let (x, y) = v.to_map(g.pos);
        s += &format!(
            "  guard at ({:.0}, {:.0}) map ({:.0}, {:.0}) look {:.0} deg sight {:.0} half {:.0} deg hearing {:.0} {:?}{}{}\n",
            g.pos[0],
            g.pos[1],
            x,
            y,
            g.look.to_degrees(),
            g.sight,
            g.half.to_degrees(),
            g.hearing,
            g.awareness,
            if g.stealth { " stealth" } else { "" },
            if g.down { " down" } else { "" }
        );
    }
    s
}

/// Whether the guard's sight (as the game tests it, without walls)
/// reaches the ground point `p` (x, z).
pub fn sees(g: &Guard, p: [f32; 2]) -> bool {
    let (dx, dz) = (p[0] - g.pos[0], p[1] - g.pos[1]);
    let d = dx.hypot(dz);
    if d >= g.sight || g.sight <= 0.0 {
        return false;
    }
    let half = if d < NEAR_RAD { NEAR_HALF } else { g.half };
    let mut a = dx.atan2(dz) - g.look;
    while a > std::f32::consts::PI {
        a -= std::f32::consts::TAU;
    }
    while a < -std::f32::consts::PI {
        a += std::f32::consts::TAU;
    }
    a.abs() < half
}

#[cfg(test)]
mod tests {
    use super::*;

    fn guard() -> Guard {
        Guard { pos: [0.0, 0.0], y: 0.0, look: 0.0, sight: 1000.0, half: rad(0x200), hearing: 300.0, awareness: Awareness::Calm, stealth: true, down: false, eye: 160.0, pitch: -1.0, walls: true, aim: 88.0 }
    }

    #[test]
    fn angles_are_quarter_turns() {
        assert!((rad(0x400) - std::f32::consts::FRAC_PI_2).abs() < 1e-6);
        assert!((rad(0x1000)).abs() < 1e-6);
    }

    #[test]
    fn sight_follows_the_games_test() {
        let g = guard();
        // Ahead within reach; behind never; beyond reach never.
        assert!(sees(&g, [0.0, 900.0]));
        assert!(!sees(&g, [0.0, -100.0]));
        assert!(!sees(&g, [0.0, 1100.0]));
        // 60 degrees off to the side: only when close (< 250).
        let side = |d: f32| [d * 60f32.to_radians().sin(), d * 60f32.to_radians().cos()];
        assert!(sees(&g, side(200.0)));
        assert!(!sees(&g, side(400.0)));
    }

    #[test]
    fn map_turns_with_the_camera() {
        let v = View {
            player: [100.0, 0.0, 100.0],
            facing: 0.0,
            fwd: [1.0, 0.0],
            right: [0.0, -1.0],
            guards: vec![],
            blockers: vec![],
            hidden: false,
        };
        // A point 50 along +x (where the camera looks) is straight up.
        let (x, y) = v.to_map([150.0, 100.0]);
        assert!(x.abs() < 1e-4 && (y - 50.0).abs() < 1e-4);
        // Direction +x (game angle 90 deg) is map angle 0 (up).
        assert!(v.map_angle(std::f32::consts::FRAC_PI_2).abs() < 1e-4);
    }
}
