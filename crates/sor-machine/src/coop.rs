//! Co-op: a second (third, fourth) player that is a real game player.
//!
//! # What the game already has
//!
//! Shadow of Rome was written with room for more than one player, and the
//! retail code still carries it:
//!
//! * `classWORK_MAN` (0x4e69e0) keeps players on work group 0, and
//!   `mpPlayer_work` (+0x480) is `[*classPLAYER; 4]`, filled by the work's
//!   unique number (`mNo`, +0xc) as `classWORK_MAN::malloc` (0x16f040)
//!   creates it. `mPlayer_num` (+0x490) counts them. 0x4e6e60 (slot 0)
//!   is "the player" most of the game reads.
//! * `classPLAYER::mPad_no` (+0x6c2) is the controller port the player
//!   reads (`Pl_analog_data_get` hands it to `classPAD`), and per-pad
//!   save stats sit 0x88 apart in `BACKUP_TABLE` (0x4be338).
//! * `classWORK_MAN::get_pl_work_adr` (0x16e300) answers a player by
//!   number (mode 0..3) or the nearest one (mode -1).
//!
//! * `classAREA::area_init` (0x1e7250) creates `mPlayer_num` players, one
//!   per `PL_ENTRY` row (0x4be338, 0x88 apart: id, kind, type, then the
//!   per-player stats), each through `classWORK_MAN::malloc` and
//!   `classPLAYER::player_init` (0x14d2a0), which builds the model and
//!   sets `mPad_no` from `PL_KIND_TBL` (0x4b0ab0 = 0,1,2,3) by the
//!   work's number. `classGAME_TASK::task_move_init` sets `mPlayer_num`
//!   to 4 in area 1 (a leftover multi-player test area), else 1.
//!
//! # What this does
//!
//! Before `area_init` the hook sets `mPlayer_num` to the players wanted,
//! so the game makes the others itself, exactly as it makes player 1;
//! after it, the others are moved beside player 1 (all start on one
//! spot). With 1 player wanted the hook writes nothing: single player is
//! untouched.

use std::sync::{Arc, Mutex};

use sor_sim::guest::Guest;

use crate::hooks::{Call, CallHook, HookCx};

pub const WORK_MAN: u32 = 0x004e_69e0;
/// `classAREA::area_init`: creates `mPlayer_num` players from the
/// `PL_ENTRY` rows (0x4be338, 0x88 apart) with `player_init`.
pub const AREA_INIT: u32 = 0x001e_7250;
/// `classWORK_MAN::malloc(group, id, type, kind)`.
pub const WORK_MALLOC: u32 = 0x0016_f040;
/// `classPLAYER::player_init(id, type, kind, PL_START_POS*)`.
pub const PLAYER_INIT: u32 = 0x0014_d2a0;
/// `classWORK_MAN::player_move` (every frame, before the players move).
pub const PLAYER_MOVE: u32 = 0x0016_e870;
/// `PL_ENTRY` rows (in `Global`): +0 id, +2 kind, +4 type.
pub const PL_ENTRY: u32 = 0x004b_e338;
pub const PL_ENTRY_SIZE: u32 = 0x88;
/// `PL_FILE_TBL` (key = id << 8 | type, file; ends at a negative key).
const PL_FILE_TBL: u32 = 0x0042_7520;
/// `classRESOURCE` and `classRESOURCE::resource_set(file, res_id, pFn)`.
const RESOURCE: u32 = 0x004b_f9c0;
const RESOURCE_SET: u32 = 0x0013_b370;
/// The free-memory pointer resource_set(.., 2, ..) loads at and bumps.
const FREE_PTR: u32 = 0x004e_cd44;
/// IMAGE0/0513: Octavianus's motion pack (8c 0a e0/e2/e6/e7/e8).
const OCTAVIANUS_MOTIONS: u32 = 513;

/// The end of the free memory the level's packs load into (0xf85000 on;
/// the system heap starts here).
const FREE_END: u32 = 0x01c1_2000;
/// Kept clear above the free pointer for the game's own later loads
/// (background streams load there).
const FREE_MARGIN: u32 = 0x0010_0000;
/// Most a player pack can spread over while loading (the biggest on the
/// disc is 2.2 MB, most of it moves player 1 already has).
const PACK_MAX: u32 = 0x0028_0000;
/// The same for Octavianus's motion pack (1.4 MB on the disc).
const MOTIONS_MAX: u32 = 0x0018_0000;
const MDR_MAN: u32 = 0x004b_1bf8;

/// Is a model / motion with this (group, id) in the model data list?
fn mdr_has(g: &mut dyn Guest, group: u8, id: u8) -> bool {
    let mut p = g.read_u32(MDR_MAN);
    for _ in 0..4096 {
        if p == 0 {
            return false;
        }
        if g.read_u8(p + 8) == group && g.read_u8(p + 9) == id {
            return true;
        }
        p = g.read_u32(p);
    }
    false
}

/// Loads a second player character's pack (and Octavianus's moves) into
/// the level's free memory, next to player 1's, the way the game loads
/// level packs. Returns the memory it took.
fn load_character(g: &mut dyn Guest, id: u16) -> Result<(u32, u32), &'static str> {
    let file = pl_file(g, id as u32, 0);
    if file < 0 {
        return Err("no such character");
    }
    let motions = id >> 4 == 1 && !mdr_has(g, 0x0a, 0xe0);
    let need = PACK_MAX + if motions { MOTIONS_MAX } else { 0 };
    let from = g.read_u32(FREE_PTR);
    if FREE_END <= from || FREE_END - from < need + FREE_MARGIN {
        return Err("no room in this level");
    }
    // Video memory: a player pack's pictures go to VRAM frame 2, which
    // only has room for player 1's (the next frame, the level's, starts
    // right after it: a second pack there drew over the floor). They go
    // at the free end of the level's frame instead, which then starts
    // after them.
    let (Some(pf), Some(lf)) = (vram_frame(g, VF_PLAYER), vram_frame(g, VF_LEVEL)) else {
        return Err("no video memory frames");
    };
    let lf_end = g.read_u32(lf + FI_HEAD) + u32::from(g.read_u16(lf + FI_SIZE));
    let lf_adr = g.read_u32(lf + FI_ADR);
    if lf_end < lf_adr + vram_need(id) {
        return Err("no room in video memory");
    }
    // Palettes the same way: player 1's palette area is full too (the
    // next one lost its first palettes), the level's has room.
    let lf_cf = g.read_u32(lf + FI_CF_NO);
    let cm = VRAM + CLUT_MAN + 8 * lf_cf;
    if lf_cf >= 5 || u32::from(g.read_u16(cm + 2)) + CLUT_NEED > g.read_u32(cm + 4) {
        return Err("no room for palettes");
    }
    let pf_cf = g.read_u32(pf + FI_CF_NO);
    let hud_tex = g.read_u32(PL_HUD_TEX);
    let saved: [u32; 4] = [g.read_u32(pf + FI_HEAD), g.read_u32(pf + FI_ADR), g.read_u32(pf + FI_ADR_S), u32::from(g.read_u16(pf + FI_SIZE))];
    g.write_u32(pf + FI_HEAD, lf_adr);
    g.write_u32(pf + FI_ADR, lf_adr);
    g.write_u32(pf + FI_ADR_S, 0);
    g.write_u16(pf + FI_SIZE, (lf_end - lf_adr) as u16);
    g.write_u32(pf + FI_CF_NO, lf_cf);
    // And an empty texture list while it loads: the game finds a texture
    // by kind in the frame, and a kind player 1's pack already has (their
    // weapon icon) was "sent again in place" over player 1's picture.
    let (first, tail) = (g.read_u32(pf + FI_FIRST_HEAD), g.read_u32(pf + FI_TAIL_HEAD));
    g.write_u32(pf + FI_FIRST_HEAD, 0);
    g.write_u32(pf + FI_TAIL_HEAD, pf + FI_ANCHOR);
    // resource_set_main takes a player pack only while
    // classRESOURCE::mpFont (+0x31c) is empty: it holds player 1's.
    let keep = g.read_u32(RESOURCE + 0x31c);
    g.write_u32(RESOURCE + 0x31c, 0);
    g.call(RESOURCE_SET, &[RESOURCE as u64, file as i64 as u64, 2, 0], &[]);
    g.write_u32(RESOURCE + 0x31c, keep);
    if motions {
        g.call(RESOURCE_SET, &[RESOURCE as u64, OCTAVIANUS_MOTIONS as u64, 2, 0], &[]);
    }
    // Loading a player pack also points the HUD's weapon box picture at
    // the new pack's first texture: player 1's again.
    g.write_u32(PL_HUD_TEX, hud_tex);
    let used_to = g.read_u32(pf + FI_ADR);
    if std::env::var_os("SOR_COOP_VRAM").is_some() {
        eprintln!(
            "coop: character {id:#x} pictures at VRAM blocks {lf_adr:#x}..{used_to:#x} (level frame ends {lf_end:#x}), palettes to {:#x} of {:#x}",
            g.read_u16(cm + 2),
            g.read_u32(cm + 4)
        );
    }
    g.write_u32(pf + FI_HEAD, saved[0]);
    g.write_u32(pf + FI_ADR, saved[1]);
    g.write_u32(pf + FI_ADR_S, saved[2]);
    g.write_u16(pf + FI_SIZE, saved[3] as u16);
    g.write_u32(pf + FI_CF_NO, pf_cf);
    // The new textures after player 1's.
    let (new_first, new_tail) = (g.read_u32(pf + FI_FIRST_HEAD), g.read_u32(pf + FI_TAIL_HEAD));
    g.write_u32(pf + FI_FIRST_HEAD, first);
    g.write_u32(pf + FI_TAIL_HEAD, tail);
    if new_first != 0 {
        g.write_u32(tail + HEAD_NEXT, new_first);
        g.write_u32(pf + FI_TAIL_HEAD, new_tail);
    }
    g.write_u32(lf + FI_ADR, used_to.max(lf_adr));
    if used_to > lf_end {
        // (Cannot happen while `vram_need` holds.)
        eprintln!("coop: character {id:#x} pictures ran past video memory ({used_to:#x} > {lf_end:#x})");
    }
    if !mdr_has(g, 0, id as u8) {
        g.write_u32(FREE_PTR, from);
        return Err("the game refused the pack");
    }
    Ok((from, g.read_u32(FREE_PTR)))
}

/// The player pack's first `TEX_INFO`, as the HUD's weapon box draws it
/// (set by the game when it loads a player pack).
const PL_HUD_TEX: u32 = 0x0050_1a60;
/// `classVRAM` (its `FRAME_INFO`s first, 0x70 bytes each).
const VRAM: u32 = 0x004e_cd50;
/// FRAME_INFO: Id (u8), Size (u16, blocks), Pix_adr_head, Pix_adr (next
/// free block), Pix_adr_s.
const FI_ID: u32 = 0x1;
const FI_SIZE: u32 = 0x2;
const FI_HEAD: u32 = 0x4;
const FI_ADR: u32 = 0x8;
const FI_ADR_S: u32 = 0xc;
/// FRAME_INFO texture list: its anchor (an embedded `_TEX_INFO_HEAD`),
/// whose next (+0x14) is the first head, and the last head; heads link by
/// `HEAD_NEXT`.
const FI_ANCHOR: u32 = 0x18;
const FI_FIRST_HEAD: u32 = 0x2c;
const FI_TAIL_HEAD: u32 = 0x30;
const HEAD_NEXT: u32 = 0x14;
/// FRAME_INFO Cf_no: which `classCLUT_MAN` (palette area) it uses.
const FI_CF_NO: u32 = 0x14;
/// classVRAM mClut_frame[5]: base block (u16), next free (u16), end (u32).
const CLUT_MAN: u32 = 0x460;
/// Palette blocks a character pack takes at most (Octavianus: 8).
const CLUT_NEED: u32 = 0x10;
/// Frame ids: player 1's pack, the level's pictures.
const VF_PLAYER: u8 = 2;
const VF_LEVEL: u8 = 3;
/// VRAM blocks (256 bytes) a character's pack takes, measured: Agrippa's
/// outfits 0x300-0x340, Octavianus's 0x200-0x280.
fn vram_need(id: u16) -> u32 {
    if id >> 4 == 1 { 0x280 } else { 0x340 }
}

/// The `FRAME_INFO` with this Id.
fn vram_frame(g: &mut dyn Guest, id: u8) -> Option<u32> {
    (0..10u32).map(|i| VRAM + 0x70 * i).find(|&f| g.read_u8(f + FI_ID) == id)
}

fn pl_file(g: &mut dyn Guest, id: u32, ty: u32) -> i32 {
    let key = (id << 8 | ty) as i32;
    for i in 0..512u32 {
        let k = g.read_u32(PL_FILE_TBL + 8 * i) as i32;
        if k < 0 {
            break;
        }
        if k == key {
            return g.read_u32(PL_FILE_TBL + 8 * i + 4) as i32;
        }
    }
    -1
}
/// `classEMNPC_CORE::emnpc_main` / `recalc`: one enemy's (or NPC's) frame.
pub const EM_MAIN: u32 = 0x0024_f9b0;
pub const EM_RECALC: u32 = 0x0024_d570;
/// `classPLAYER::player_main` / `player_after_main` / `recalc`.
pub const PL_MAIN: u32 = 0x0014_d1e0;
pub const PL_AFTER: u32 = 0x0014_cea0;
pub const PL_RECALC: u32 = 0x0014_ce60;
/// `classCAMERA_CTRL::move`: the game camera (and the PC orbit camera
/// inside it) follows "player 1"'s position.
pub const CAM_MOVE: u32 = 0x0026_9450;
/// `classWORK_MAN::get_pl_work_adr(mode, pos)`.
pub const GET_PL: u32 = 0x0016_e300;
/// `Pl_move_die(classPLAYER*)`: the death routine (mRno1 0x44). Step 2
/// counts mTimer0 down and at 0 starts the game over.
pub const PL_MOVE_DIE: u32 = 0x0016_02d0;
/// mRno0..mRno3 (routine numbers, one byte each).
const RNO: u32 = 0x14;
const RNO_DIE: u8 = 0x44;
const TIMER0: u32 = 0x270;
/// classPLAYER::m30 (u64 flags); Pl_move_die sets bit 34 each tick.
const FLAGS30: u32 = 0x30;
/// classPLAYER::mMuteki_flag (invincible while nonzero).
const MUTEKI: u32 = 0x4cd;
/// classPLAYER::mCondition (u64).
const CONDITION: u32 = 0x20;
/// mCondition bits a finished death leaves set.
const DIE_CONDITION: u64 = 0x0008_0000_0000_0041;
/// A downed player's mTimer0 while held: HELD + revive progress.
const HELD: i16 = 0x4000;
/// Revive: a standing partner within this distance...
const REVIVE_RANGE: f64 = 140.0;
/// ...for this many ticks (2 s) brings a downed player back...
pub const REVIVE_TICKS: i16 = 120;
/// ...with this share of full life.
const REVIVE_LIFE_DIV: i16 = 3;
const SPACING: f32 = 80.0;
/// `classWORK_MAN::mpPlayer_work[4]`.
pub const PLAYER_SLOTS: u32 = WORK_MAN + 0x480;
pub const PLAYER_NUM: u32 = WORK_MAN + 0x490;

// classOBJ_MODEL / classPLAYER
pub(crate) const POS: u32 = 0x90;
pub(crate) const POS_OLD: u32 = 0xa0;
const POS_B: u32 = 0x390;
pub const PAD_NO: u32 = 0x6c2;
pub const LIFE: u32 = 0x382;
/// `classCHARACTER::mpTarget`.
pub const TARGET: u32 = 0x514;
/// `classPLAYER::mPl_no` (the work's number, = its slot).
const PL_NO: u32 = 0xc;

/// What the host wants.
#[derive(Debug, Clone, Default)]
pub struct State {
    /// Players wanted in all (1 = single player, nothing done).
    pub want: u8,
    /// Players made so far: (slot, work address).
    pub made: Vec<(u8, u32)>,
    /// Creates the game refused (work pool full / no resource).
    pub refused: u32,
    pub log: Vec<String>,
    /// Drop-in: make the missing players at the next frame (mid-fight).
    pub join_now: bool,
    /// Calls run with another player swapped in as "the player".
    pub swaps: u64,
    /// Enemy calls seen.
    pub enemy_calls: u64,
    /// Players brought back by a partner.
    pub revives: u32,
    /// Character per slot (`PL_ENTRY` id: 0x00 Agrippa, 0x10
    /// Octavianus); None keeps what the game has in the row.
    pub chars: [Option<u16>; 4],
    /// Gear per slot: helmet, shoulder guard, shield (index into `GEAR`
    /// + 1; 0 = none).
    pub gear: [[u8; 3]; 4],
    /// Online: players whose PC has dropped out (bit per slot). Their
    /// character stays where it is, takes no damage, and counts for
    /// nothing (camera, enemies, revives, game over) until they are back.
    pub away: u8,
    /// Split screen (local co-op): the game's camera follows player 1
    /// only, and `views` says where every player stands from it.
    pub split: bool,
    /// With `split`, after each camera move: per player still in (slot
    /// order) their position now and one tick before (world units; x y
    /// z). The first is the one the camera follows.
    pub views: Vec<(u8, [f32; 3], [f32; 3])>,
    /// `views` as the newest trial ([`crate::live`]) has them: where the
    /// players are heading in this 60th. Empty until one ran.
    pub live_views: Vec<(u8, [f32; 3], [f32; 3])>,
}

/// [`State::views`] for a picture on the way from the last step to the
/// next: each player's place where the trial has it and where the step left
/// it. `None` when they are not the same players.
pub fn views_ahead(now: &[(u8, [f32; 3], [f32; 3])], to: &[(u8, [f32; 3], [f32; 3])]) -> Option<Vec<(u8, [f32; 3], [f32; 3])>> {
    (now.len() == to.len() && now.iter().zip(to).all(|(n, t)| n.0 == t.0)).then(|| now.iter().zip(to).map(|(n, t)| (n.0, t.1, n.1)).collect())
}

pub type Handle = Arc<Mutex<State>>;

pub struct CoopHooks {
    st: Handle,
    /// "The player" (slot 0 of `mpPlayer_work`) as it was before each
    /// swapped call, innermost last. Empty between frames.
    swapped: Vec<u32>,
    /// Player 1's position words (mPos, mPos_old) while the camera runs
    /// with the players' middle in their place.
    cam_saved: Option<(u32, [u32; 8])>,
    /// The last [`talk_owner`] (for the SOR_COOP_TALK_LOG print only).
    talk_seen: Option<u32>,
    /// Pad 0's `trg` / `rep` words while [`MSG_QUEUE_MOVE`] runs with every
    /// player's buttons in them, innermost last.
    msg_saved: Vec<(u32, u32)>,
    /// While a trial runs: the state and `talk_seen` from before it.
    trial: Option<Box<(State, Option<u32>)>>,
}

fn lock(h: &Handle) -> std::sync::MutexGuard<'_, State> {
    h.lock().unwrap_or_else(|e| e.into_inner())
}

/// Puts player `w` beside player 1 (`p1`): player 1's position, moved
/// `SPACING` per slot along x.
fn place_beside(g: &mut dyn Guest, p1: u32, w: u32, slot: u32) {
    let dx = sor_ps2::Ps2F32::from_f32_bits(SPACING * slot as f32);
    for base in [POS, POS_OLD, POS_B] {
        for i in 0..3u32 {
            let v = g.read_f32(p1 + POS + 4 * i);
            g.write_f32(w + base + 4 * i, if i == 0 { v + dx } else { v });
        }
    }
}

/// Word `i` of a player's `mPos` (0..4) then `mPos_old` (4..8).
fn pos_word(w: u32, i: u32) -> u32 {
    if i < 4 {
        w + POS + 4 * i
    } else {
        w + POS_OLD + 4 * (i - 4)
    }
}

/// Players alive now: (slot, work).
fn players(g: &mut dyn Guest) -> Vec<(u32, u32)> {
    (0..4u32)
        .filter_map(|s| {
            let w = g.read_u32(PLAYER_SLOTS + 4 * s);
            (w != 0 && g.read_u8(w) & 8 == 0).then_some((s, w))
        })
        .collect()
}

/// [`players`] without those marked away (`away`: bit per slot).
fn active(g: &mut dyn Guest, away: u8) -> Vec<(u32, u32)> {
    let mut ps = players(g);
    ps.retain(|&(s, _)| away & 1 << s == 0);
    ps
}

/// Nobody plays but player 1 (whom the game's own code already looks at).
/// One other player on their own, player 1 being away, does not count.
fn only_first(ps: &[(u32, u32)]) -> bool {
    matches!(ps, [] | [(0, _)])
}

/// `classAREA`'s second flags word, and its "the game is paused" bit.
const AREA_FLAGS2: usize = 0x004e_a170;
const PAUSED: u32 = 0x80_0000;

/// Player 1 is away: whether the one who leads now should have pad 1's
/// whole pad this frame. True where the game reads pad 1 as "the player's
/// choice" and not as player 1's own moves: paused, outside an area
/// (menus, game over), or with nobody left standing. Read from game
/// memory only, so it is the same on every PC and after a rollback.
pub fn lead_has_pad1(m: &crate::Machine, away: u8) -> bool {
    let word = |a: usize| m.ram.main.get(a..a + 4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    if word(AREA_FLAGS2) & PAUSED != 0 || !crate::transition::travel(m).in_area {
        return true;
    }
    let life = |w: usize| m.ram.main.get(w + LIFE as usize..w + LIFE as usize + 2).map_or(0, |b| i16::from_le_bytes([b[0], b[1]]));
    let here: Vec<usize> = (0..4).filter(|k| away & 1 << k == 0).map(|k| word(PLAYER_SLOTS as usize + 4 * k) as usize).filter(|&w| w != 0).collect();
    !here.is_empty() && here.iter().all(|&w| life(w) < 0)
}

/// `Pl_life_set(this, life change, flag)`: every change to a player's life.
const PL_LIFE_SET: u32 = 0x0015_9420;

/// `check_round_items(classCOCKPIT *)`: the action prompts around "the
/// player" (talk, pick up, switches), read from that player's pad. It only
/// ever looks at player 1, so in co-op the others could never talk to
/// anyone; it runs for the player next to someone to talk to.
pub const CHECK_ROUND_ITEMS: u32 = 0x0020_9c30;
/// `classMESSAGE::queue_move`: the text box, turned on by the buttons of
/// pad 0 only (`PAD_WORK[0]` trg / rep). In co-op every player's buttons
/// count while it runs, so whoever started a talk can read it through.
pub const MSG_QUEUE_MOVE: u32 = 0x0021_7200;
/// `PAD_WORK[n]` (`0x3c` apart): `trg` +0, `rep` +4.
const PAD_WORK: u32 = 0x004b_d318;
const PAD_WORK_SIZE: u32 = 0x3c;
/// `classWORK_MAN::mpEm_list` and `mpNpc_list`: who can be talked to.
const TALK_LISTS: [u32; 2] = [WORK_MAN + 4, WORK_MAN + 8];
/// The talk search's reach (`talkable_search_near` is called with 150).
const TALK_REACH: f64 = 150.0;

/// Where the people who can be talked to now stand (x, z), as
/// `talkable_search_near` (0x203230) picks them.
fn talkable(g: &mut dyn Guest) -> Vec<[f64; 2]> {
    let mut people = Vec::new();
    for head in TALK_LISTS {
        let mut list = g.read_u32(head);
        let mut n = 0;
        while list != 0 && list < 0x0200_0000 && n < 256 {
            n += 1;
            // WORK_MAN_LIST: pNext +0, pObj +4.
            let em = g.read_u32(list + 4);
            list = g.read_u32(list);
            if em == 0 || em >= 0x0200_0000 {
                continue;
            }
            let attr = g.read_u64(em + 0x30);
            if g.read_u8(em) & 4 == 0 || attr & 0x10_0000_0000 != 0 || attr & 0x4_0000_0000 != 0 {
                continue;
            }
            // mTalk_enable_flag 1, mTalk_start_flag 0.
            if g.read_i8(em + 0x754) != 1 || g.read_i8(em + 0x755) != 0 {
                continue;
            }
            let model = g.read_u32(em + 0xe0);
            if model == 0 || model >= 0x0200_0000 {
                continue;
            }
            people.push([g.read_f32(model + 0x30).to_f64(), g.read_f32(model + 0x38).to_f64()]);
        }
    }
    people
}

/// The player [`CHECK_ROUND_ITEMS`] should work for: player 1 when they
/// have someone to talk to in reach (or nobody has), otherwise the first
/// other player who has. Read from RAM only (no state of its own), so it
/// is the same on every PC and after a rollback.
fn talk_owner(g: &mut dyn Guest, away: u8) -> Option<u32> {
    let ps = active(g, away);
    if only_first(&ps) {
        return None;
    }
    let people = talkable(g);
    if people.is_empty() {
        return None;
    }
    let near = |g: &mut dyn Guest, w: u32| {
        let (x, z) = (g.read_f32(w + POS).to_f64(), g.read_f32(w + POS + 8).to_f64());
        people.iter().any(|p| (p[0] - x).hypot(p[1] - z) < TALK_REACH)
    };
    if ps[0].0 == 0 && near(g, ps[0].1) {
        return None;
    }
    ps.iter().find(|&&(s, w)| s != 0 && !is_down(g, w) && near(g, w)).map(|&(_, w)| w)
}

/// The player an enemy at `em` goes for. The game's own target search
/// (`classLOCKON_MAN`) already sees every player, and the enemy keeps the
/// one it picked in `mpTarget`; the code that reads "the player" directly
/// should agree with it. With no player as its target: the nearest one
/// still standing (life > 0), else the nearest; ties go to the lower slot.
/// All from guest RAM, so runs, snapshots and rollback stay
/// deterministic.
fn target_for(g: &mut dyn Guest, em: u32, ps: &[(u32, u32)]) -> u32 {
    // Team Fights: players on both sides. Only those this one is out for.
    let foes: Vec<(u32, u32)>;
    let mut ps = ps;
    if VERSUS.load(std::sync::atomic::Ordering::Relaxed) {
        let mask = g.read_u8(em + crate::team_fights::LOCK_MASK);
        foes = ps.iter().copied().filter(|&(_, w)| mask >> (g.read_u8(w + crate::team_fights::GROUP) & 7) & 1 != 0).collect();
        if !foes.is_empty() {
            ps = &foes;
        }
    }
    let t = g.read_u32(em + TARGET);
    if ps.iter().any(|&(_, w)| w == t) && (g.read_i16(t + LIFE) >= 0 || !ps.iter().any(|&(_, w)| g.read_i16(w + LIFE) >= 0)) {
        return t;
    }
    let ex = g.read_f32(em + POS).to_f64();
    let ez = g.read_f32(em + POS + 8).to_f64();
    let mut best: Option<(bool, f64, u32)> = None;
    for &(_, w) in ps {
        let dx = g.read_f32(w + POS).to_f64() - ex;
        let dz = g.read_f32(w + POS + 8).to_f64() - ez;
        let down = g.read_i16(w + LIFE) < 0;
        let k = (down, dx * dx + dz * dz, w);
        if best.is_none_or(|b| (k.0, k.1) < (b.0, b.1)) {
            best = Some(k);
        }
    }
    let pick = best.map_or(ps[0].1, |b| b.2);
    // Its target went down: it turns to a player still standing, for
    // good (the enemy's own code reads mpTarget too).
    if ps.iter().any(|&(_, w)| w == t) && g.read_i16(pick + LIFE) >= 0 {
        g.write_u32(em + TARGET, pick);
    }
    pick
}

/// Tests: player `w` falls, as from a deadly blow.
pub fn knock_down(g: &mut dyn Guest, w: u32) {
    g.write_u16(w + LIFE, 0xffff);
    for (i, v) in [1u8, RNO_DIE, 0, 0].into_iter().enumerate() {
        g.write_u8(w + RNO + i as u32, v);
    }
}

/// A player who is down (dying routine, life below 0).
pub fn is_down(g: &mut dyn Guest, w: u32) -> bool {
    g.read_i16(w + LIFE) < 0 && g.read_u8(w + RNO + 1) == RNO_DIE
}

/// Offsets for reading a player's down state straight from RAM (hosts):
/// (mLife, mRno1, mRno2, mTimer0).
pub const DOWN_FIELDS: (u32, u32, u32, u32) = (LIFE, RNO + 1, RNO + 2, TIMER0);

/// Down state from those fields: None = standing; Some(None) = down,
/// still falling; Some(Some(p)) = lying, revive progress p of
/// `REVIVE_TICKS`.
pub fn down_state(life: i16, rno1: u8, rno2: u8, timer: i16) -> Option<Option<i16>> {
    if life >= 0 || rno1 != RNO_DIE {
        return None;
    }
    Some((rno2 == 2 && timer >= HELD).then_some(timer - HELD))
}

/// Revive progress (0..REVIVE_TICKS) of a held, downed player; None when
/// not held.
pub fn revive_progress(g: &mut dyn Guest, w: u32) -> Option<i16> {
    let (l, r1, r2, t) = DOWN_FIELDS;
    down_state(g.read_i16(w + l), g.read_u8(w + r1), g.read_u8(w + r2), g.read_i16(w + t)).flatten()
}

/// The real player 1 while a swapped call runs (slot 0 then holds the
/// swapped-in character); 0 when nothing is swapped.
pub static OUTER_P1: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// The 4 player slots as they really are (slot 0 = player 1 even inside a
/// swapped call).
pub fn real_players(g: &mut dyn Guest) -> [u32; 4] {
    let mut ps = [0u32; 4];
    for (s, p) in ps.iter_mut().enumerate() {
        *p = g.read_u32(PLAYER_SLOTS + 4 * s as u32);
    }
    let p1 = OUTER_P1.load(std::sync::atomic::Ordering::Relaxed);
    if p1 != 0 {
        ps[0] = p1;
    }
    ps
}

/// Players away now (bit per slot), as [`State::away`]: for the modes'
/// round rules.
pub static AWAY: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// Set (each frame) while Fight Each Other or Team Fights runs: a downed
/// player stays down with no partner revive and no game over.
pub static VERSUS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// A downed player back on their feet at once with `life` (no get-up
/// animation): routine 01 00 00 00, death flag cleared.
pub fn stand_up(g: &mut dyn Guest, pl: u32, life: i16) {
    g.write_u16(pl + LIFE, life as u16);
    for (i, v) in [1u8, 0, 0, 0].into_iter().enumerate() {
        g.write_u8(pl + RNO + i as u32, v);
    }
    g.write_u16(pl + TIMER0, 0);
    let f = g.read_u64(pl + FLAGS30);
    g.write_u64(pl + FLAGS30, f & !0x4_0000_0000);
    // The death routine made them untouchable (mMuteki_flag) and left
    // its marks in mCondition (+0x20, last frame's copy +0x28): without
    // this a revived player could never be hit again.
    g.write_u8(pl + MUTEKI, 0);
    for c in [CONDITION, CONDITION + 8] {
        let v = g.read_u64(pl + c);
        g.write_u64(pl + c, v & !DIE_CONDITION);
    }
}

/// Headless tests: player 1 falls, as from a deadly blow.
pub(crate) fn fall(g: &mut dyn Guest) {
    let pl = g.read_u32(PLAYER_SLOTS);
    fall_down(g, pl);
}

/// The host's play test: player 1 falls, as from a deadly blow.
pub fn fall_now(m: &mut crate::Machine) {
    let ram = &mut m.ram;
    let pl = (0..4).fold(0u32, |v, i| v | u32::from(ram.rd(PLAYER_SLOTS + i)) << (8 * i));
    if pl == 0 {
        return;
    }
    for (a, v) in [(LIFE, 0xffu8), (LIFE + 1, 0xff), (RNO, 1), (RNO + 1, RNO_DIE), (RNO + 2, 0), (RNO + 3, 0)] {
        ram.wr(pl + a, v);
    }
}

/// Tests: this player falls, as from a deadly blow.
pub(crate) fn fall_down(g: &mut dyn Guest, pl: u32) {
    g.write_u16(pl + LIFE, 0xffff);
    for (i, v) in [1u8, RNO_DIE, 0, 0].into_iter().enumerate() {
        g.write_u8(pl + RNO + i as u32, v);
    }
}

/// Moves a player (position, last position, base position).
pub fn put(g: &mut dyn Guest, pl: u32, at: [sor_ps2::Ps2F32; 3]) {
    for base in [POS, POS_OLD, POS_B] {
        for (i, v) in at.iter().enumerate() {
            g.write_f32(pl + base + 4 * i as u32, *v);
        }
    }
}

impl CoopHooks {
    /// Before a call that acts for one character: make "the player" the
    /// one it should see. Enemies: their target. Players 2..4: themselves
    /// (the player code reads 0x4e6e60 for "me" in places, e.g. lock-on).
    fn swap_in(&mut self, g: &mut dyn Guest, call: &Call) {
        let this = call.int.first().copied().unwrap_or(0) as u32;
        let p1 = g.read_u32(PLAYER_SLOTS);
        let who = match call.addr {
            EM_MAIN | EM_RECALC => {
                let away = {
                    let mut st = lock(&self.st);
                    st.enemy_calls += 1;
                    st.away
                };
                let ps = active(g, away);
                if only_first(&ps) {
                    None
                } else {
                    Some(target_for(g, this, &ps))
                }
            }
            CHECK_ROUND_ITEMS => {
                let away = lock(&self.st).away;
                let who = talk_owner(g, away);
                if who != self.talk_seen && std::env::var_os("SOR_COOP_TALK_LOG").is_some() {
                    eprintln!("coop: action prompts now for {}", who.map_or("player 1".into(), |w| format!("{w:#x}")));
                }
                self.talk_seen = who;
                who
            }
            _ => (this != p1 && g.read_u32(PLAYER_SLOTS + 4) != 0).then_some(this),
        };
        match who {
            Some(w) if w != p1 => {
                lock(&self.st).swaps += 1;
                self.swapped.push(p1);
                g.write_u32(PLAYER_SLOTS, w);
            }
            _ => self.swapped.push(0),
        }
        self.note_outer();
    }

    fn note_outer(&self) {
        let p1 = self.swapped.iter().copied().find(|&w| w != 0).unwrap_or(0);
        OUTER_P1.store(p1, std::sync::atomic::Ordering::Relaxed);
    }

    fn swap_out(&mut self, g: &mut dyn Guest) {
        if let Some(p1) = self.swapped.pop() {
            if p1 != 0 {
                g.write_u32(PLAYER_SLOTS, p1);
            }
        }
        self.note_outer();
    }

    /// Shared camera: while the camera works, player 1 "stands" in the
    /// middle of all players (put back right after, so nothing else sees
    /// it). The game's camera and the PC orbit camera then frame them all.
    fn camera_in(&mut self, g: &mut dyn Guest) {
        let (away, split) = {
            let st = lock(&self.st);
            (st.away, st.split)
        };
        let ps = active(g, away);
        if split {
            // Each player gets a view of their own: the camera stays on
            // player 1, the others' offsets go to the renderer.
            let at = |g: &mut dyn Guest, w: u32, base: u32| -> [f32; 3] { std::array::from_fn(|i| f32::from_bits(g.read_u32(w + base + 4 * i as u32))) };
            let views = if !only_first(&ps) { ps.iter().map(|&(slot, w)| (slot as u8, at(g, w, POS), at(g, w, POS_OLD))).collect() } else { Vec::new() };
            lock(&self.st).views = views;
            return;
        }
        let p1 = g.read_u32(PLAYER_SLOTS);
        if only_first(&ps) || p1 == 0 {
            return;
        }
        let mut words = [0u32; 8];
        for (i, w) in words.iter_mut().enumerate() {
            *w = g.read_u32(pos_word(p1, i as u32));
        }
        let n = ps.len() as f32;
        for axis in [0u32, 2] {
            let sum: f32 = ps.iter().map(|&(_, w)| f32::from_bits(g.read_u32(w + POS + 4 * axis))).sum();
            let mid = sor_ps2::Ps2F32::from_f32_bits(sum / n);
            g.write_f32(p1 + POS + 4 * axis, mid);
            g.write_f32(p1 + POS_OLD + 4 * axis, mid);
        }
        self.cam_saved = Some((p1, words));
    }

    fn camera_out(&mut self, g: &mut dyn Guest) {
        if let Some((p1, words)) = self.cam_saved.take() {
            for (i, w) in words.iter().enumerate() {
                g.write_u32(pos_word(p1, i as u32), *w);
            }
        }
    }

    /// Before the text box runs: pad 0's buttons plus every other
    /// player's (by their pad, `mPad_no`). Not while the game is paused:
    /// the pause menu's questions ("Quit?") are the one's who paused, and
    /// the others, still pressing to fight, would answer them.
    fn msg_pads_in(&mut self, g: &mut dyn Guest) {
        let (trg, rep) = (g.read_u32(PAD_WORK), g.read_u32(PAD_WORK + 4));
        self.msg_saved.push((trg, rep));
        if g.read_u32(AREA_FLAGS2 as u32) & PAUSED != 0 {
            return;
        }
        let away = lock(&self.st).away;
        let (mut t, mut r) = (trg, rep);
        for (_, w) in active(g, away) {
            let pad = u32::from(g.read_u8(w + PAD_NO));
            if pad != 0 && pad < 4 {
                t |= g.read_u32(PAD_WORK + pad * PAD_WORK_SIZE);
                r |= g.read_u32(PAD_WORK + pad * PAD_WORK_SIZE + 4);
            }
        }
        g.write_u32(PAD_WORK, t);
        g.write_u32(PAD_WORK + 4, r);
    }

    fn msg_pads_out(&mut self, g: &mut dyn Guest) {
        if let Some((trg, rep)) = self.msg_saved.pop() {
            g.write_u32(PAD_WORK, trg);
            g.write_u32(PAD_WORK + 4, rep);
        }
    }

    /// `get_pl_work_adr(0, ..)` ("player 1") while swapped answers the
    /// swapped-in player instead.
    fn redirect_get_pl(&mut self, g: &mut dyn Guest, call: &mut Call) {
        if self.swapped.last().is_some_and(|&p| p != 0) && call.int.get(1) == Some(&0) {
            let now = g.read_u32(PLAYER_SLOTS);
            call.int[1] = g.read_u8(now + PL_NO) as u64;
        }
    }

    /// Drop-in join: what `area_init` does for one player, now.
    fn join(&mut self, g: &mut dyn Guest) {
        let want = {
            let mut st = lock(&self.st);
            if !std::mem::take(&mut st.join_now) {
                return;
            }
            st.want.min(4)
        };
        let p1 = g.read_u32(PLAYER_SLOTS);
        if p1 == 0 {
            return;
        }
        g.write_u8(PLAYER_NUM, want.max(1));
        self.set_chars(g, want);
        // The first partner this area (a run carried on mid-level): player
        // 1 has not had their gear yet either.
        if lock(&self.st).made.is_empty() {
            self.put_gear(g, 0, p1);
        }
        for slot in 1..want as u32 {
            if g.read_u32(PLAYER_SLOTS + 4 * slot) != 0 {
                continue;
            }
            let row = PL_ENTRY + PL_ENTRY_SIZE * slot;
            let (id, kind, ty) = (g.read_u16(row) as u64, g.read_u16(row + 2) as u64, g.read_u16(row + 4) as u64);
            let (w, _) = g.call(WORK_MALLOC, &[WORK_MAN as u64, 0, id, 0, kind], &[]);
            let w = w as u32;
            if w == 0 {
                let mut st = lock(&self.st);
                st.refused += 1;
                st.log.push(format!("coop: slot {slot}: no work for a player"));
                continue;
            }
            // Player 1's placement (`mPos_b`: x y z 1.0) reads as a
            // PL_START_POS (position, then a facing of 0).
            g.call(PLAYER_INIT, &[w as u64, id, ty, kind, (p1 + POS_B) as u64], &[]);
            place_beside(g, p1, w, slot);
            let mut st = lock(&self.st);
            st.made.push((slot as u8, w));
            st.log.push(format!("coop: slot {slot}: joined, player {w:#x} pad {}", g.read_u8(w + PAD_NO)));
            drop(st);
            self.put_gear(g, slot as u8, w);
        }
    }

    /// Before `classAREA::area_init`: how many players it creates.
    /// Downed, not dead: while another player stands, a player's death
    /// routine stops at its last step (lying on the ground) instead of
    /// running out into the game over. A partner standing close for
    /// `REVIVE_TICKS` brings them back. Progress lives in the downed
    /// player's mTimer0 (guest RAM), so snapshots and rollback keep it.
    /// Returns true when the call is to be skipped (just revived).
    fn die_tick(&mut self, g: &mut dyn Guest, pl: u32) -> bool {
        if std::env::var_os("SOR_COOP_DIEDBG").is_some() {
            let (r2, t) = (g.read_u8(pl + RNO + 2), g.read_i16(pl + TIMER0));
            lock(&self.st).log.push(format!("DIE {pl:x} rno2 {r2} t {t}"));
        }
        if g.read_u8(pl + RNO + 2) != 2 {
            return false;
        }
        let t = g.read_i16(pl + TIMER0);
        if t < HELD && t > 1 {
            return false; // still falling: the game's own count
        }
        if VERSUS.load(std::sync::atomic::Ordering::Relaxed) {
            // Fight Each Other: no partner revives and no game over; the
            // round logic (coop_modes) brings everyone back.
            g.write_u16(pl + TIMER0, (HELD + 1) as u16);
            return false;
        }
        let away = lock(&self.st).away;
        let mut ps = active(g, away);
        // Inside a swapped call (player 2's own routine), slot 0 holds the
        // swapped-in player: the real player 1 is the outermost saved one.
        if let (Some(&p1), Some(first)) = (self.swapped.iter().find(|&&w| w != 0), ps.first_mut()) {
            if first.0 == 0 {
                first.1 = p1;
            }
        }
        let standing: Vec<u32> = ps.iter().map(|&(_, w)| w).filter(|&w| w != pl && g.read_i16(w + LIFE) >= 0).collect();
        if standing.is_empty() {
            // Everyone is down: let the count run out (game over).
            if t >= HELD {
                g.write_u16(pl + TIMER0, (1) as u16);
            }
            return false;
        }
        let mut progress = if t >= HELD { t - HELD } else { 0 };
        let (x, z) = (g.read_f32(pl + POS).to_f64(), g.read_f32(pl + POS + 8).to_f64());
        let near = standing.iter().any(|&w| {
            let dx = g.read_f32(w + POS).to_f64() - x;
            let dz = g.read_f32(w + POS + 8).to_f64() - z;
            dx * dx + dz * dz <= REVIVE_RANGE * REVIVE_RANGE
        });
        progress = if near { progress + 1 } else { (progress - 2).max(0) };
        if progress >= REVIVE_TICKS {
            let max = g.read_i16(pl + LIFE - 2);
            stand_up(g, pl, (max / REVIVE_LIFE_DIV).max(1));
            let mut st = lock(&self.st);
            st.revives += 1;
            st.log.push(format!("COOP revived {pl:x}"));
            return true;
        }
        // Pl_move_die takes one off before it checks for 0.
        g.write_u16(pl + TIMER0, (HELD + progress + 1) as u16);
        false
    }

    fn before_area(&mut self, g: &mut dyn Guest) {
        let want = lock(&self.st).want.min(4);
        if want > 1 {
            g.write_u8(PLAYER_NUM, want);
            self.set_chars(g, want);
        }
    }

    /// Each extra player's character: the `PL_ENTRY` row's id. Slot 0
    /// stays the story's own character.
    fn set_chars(&mut self, g: &mut dyn Guest, want: u8) {
        let chars = lock(&self.st).chars;
        let mut have = vec![g.read_u16(PL_ENTRY) & 0xff];
        for slot in 1..want.min(4) as u32 {
            let row = PL_ENTRY + PL_ENTRY_SIZE * slot;
            let Some(id) = chars[slot as usize] else {
                // Nobody picked: what the game has in the row, unless this
                // level has no such model (joining an Octavianus level, whose
                // rows still say Agrippa, never came back from sizing it).
                let (own, now) = (g.read_u16(PL_ENTRY), g.read_u16(row));
                if now != own && !mdr_has(g, 0, now as u8) && mdr_has(g, 0, own as u8) {
                    g.write_u16(row, own);
                }
                continue;
            };
            if have.contains(&id) || mdr_has(g, 0, id as u8) {
                g.write_u16(row, id);
                continue;
            }
            let l = match load_character(g, id) {
                Ok((from, to)) => {
                    have.push(id);
                    g.write_u16(row, id);
                    format!("coop: slot {slot}: character {id:#x} loaded {from:#x}..{to:#x}")
                }
                Err(why) => {
                    // The level's own character instead.
                    let own = g.read_u16(PL_ENTRY);
                    g.write_u16(row, own);
                    format!("coop: slot {slot}: character {id:#x} not loaded ({why}), using {own:#x}")
                }
            };
            lock(&self.st).log.push(l);
        }
    }

    /// After it: every player stands on the one start spot; put the
    /// others beside player 1, and note them.
    fn after_area(&mut self, g: &mut dyn Guest) {
        let want = lock(&self.st).want.min(4);
        if want <= 1 {
            return;
        }
        let p1 = g.read_u32(PLAYER_SLOTS);
        let mut st = lock(&self.st);
        st.made.clear();
        for slot in 1..want as u32 {
            let w = g.read_u32(PLAYER_SLOTS + 4 * slot);
            if w == 0 || p1 == 0 {
                st.refused += 1;
                st.log.push(format!("coop: slot {slot}: no player made"));
                continue;
            }
            place_beside(g, p1, w, slot);
            st.made.push((slot as u8, w));
            st.log.push(format!(
                "coop: slot {slot}: player {w:#x} pad {} life {}",
                g.read_u8(w + PAD_NO),
                g.read_i16(w + LIFE)
            ));
        }
        let made = st.made.clone();
        drop(st);
        for slot in 0..want {
            let w = if slot == 0 { p1 } else { made.iter().find(|m| m.0 == slot).map_or(0, |m| m.1) };
            self.put_gear(g, slot, w);
        }
    }

    /// Puts on the gear chosen for `slot` (helmet, shoulder guard, shield)
    /// that the level has loaded; anything else is skipped.
    fn put_gear(&mut self, g: &mut dyn Guest, slot: u8, w: u32) {
        let pick = lock(&self.st).gear[slot as usize & 3];
        if w == 0 || pick == [0; 3] {
            return;
        }
        let mut log = Vec::new();
        for (kind, &n) in pick.iter().enumerate() {
            let Some(&(id, no, name)) = (n as usize).checked_sub(1).and_then(|i| GEAR[kind].get(i)) else { continue };
            if !mdr_has(g, GEAR_GROUP, id as u8) {
                log.push(format!("coop: slot {slot}: {name} not in this level"));
                continue;
            }
            let (r, _) = g.call(WEAPON_EQUIP, &[w as u64, id as u64, 0, 0, no as u64, 0, (-1i64) as u64], &[]);
            log.push(format!("coop: slot {slot}: {name} {}", if r == 0 { "refused" } else { "on" }));
        }
        lock(&self.st).log.extend(log);
    }
}

/// Model group of weapons and worn gear in the `MDR` list.
const GEAR_GROUP: u8 = 4;
/// Gear a player can start with, per kind: (`WEAPON_DATA` id, attach
/// point, name). Ids from `player_weapon_init`'s per-player kit; all are
/// in the arena and most early area packs.
pub const GEAR: [&[(u16, u8, &str)]; 3] = [
    &[(0x36, 10, "Iron helmet"), (0x37, 10, "Gold helmet"), (0x43, 10, "Crested helmet")],
    &[(0x32, 6, "Iron shoulder guard"), (0x34, 6, "Gold shoulder guard")],
    &[(0x30, 2, "Round shield")],
];
/// Gear work: its `WEAPON_DATA` id (u16) and the owner it hangs on (a
/// pointer into the owner's work).
pub const GEAR_ID: u32 = 0x2;
pub const GEAR_OWNER: u32 = 0x384;

pub fn is_gear(id: u16) -> bool {
    GEAR.iter().any(|k| k.iter().any(|g| g.0 == id))
}

/// `classCHARACTER::weapon_equip(id, type, kind, parent_no, pos, life)`.
const WEAPON_EQUIP: u32 = 0x001b_7910;

impl CallHook for CoopHooks {
    fn name(&self) -> &str {
        "coop"
    }

    fn net_save(&self, w: &mut sor_platform::Writer) -> bool {
        let s = lock(&self.st);
        w.u8(s.want);
        w.len(s.made.len());
        for &(a, b) in &s.made {
            w.u8(a);
            w.u32(b);
        }
        w.u32(s.refused);
        w.bool(s.join_now);
        w.u64(s.swaps);
        w.u64(s.enemy_calls);
        w.u32(s.revives);
        for c in s.chars {
            w.u16(c.map_or(0xffff, |v| v));
        }
        for g in s.gear {
            for v in g {
                w.u8(v);
            }
        }
        w.u8(s.away);
        true
    }

    fn net_load(&mut self, r: &mut sor_platform::Reader<'_>) -> Result<(), sor_platform::SnapError> {
        let want = r.u8()?;
        let n = r.len(64)?;
        let mut made = Vec::with_capacity(n);
        for _ in 0..n {
            made.push((r.u8()?, r.u32()?));
        }
        let (refused, join_now, swaps, enemy_calls, revives) = (r.u32()?, r.bool()?, r.u64()?, r.u64()?, r.u32()?);
        let mut chars = [None; 4];
        for c in &mut chars {
            let v = r.u16()?;
            *c = (v != 0xffff).then_some(v);
        }
        let mut gear = [[0u8; 3]; 4];
        for g in &mut gear {
            for v in g {
                *v = r.u8()?;
            }
        }
        let away = r.u8()?;
        let mut s = lock(&self.st);
        let log = std::mem::take(&mut s.log);
        // This PC's own: how it shows the game.
        let (split, views) = (s.split, std::mem::take(&mut s.views));
        *s = State { want, made, refused, log, join_now, swaps, enemy_calls, revives, chars, gear, away, split, views, live_views: Vec::new() };
        Ok(())
    }

    fn rewind_save(&self) -> Option<Box<dyn std::any::Any + Send>> {
        let mut s = lock(&self.st).clone();
        s.log = Vec::new();
        Some(Box::new(s))
    }

    fn rewind_load(&mut self, state: &(dyn std::any::Any + Send)) {
        if let Some(s) = state.downcast_ref::<State>() {
            let mut st = lock(&self.st);
            let log = std::mem::take(&mut st.log);
            let split = st.split;
            let live_views = std::mem::take(&mut st.live_views);
            *st = State { log, split, live_views, ..s.clone() };
        }
    }

    /// The shared camera, who an enemy and each player's own code takes for
    /// "the player", and a fallen partner: all of it shows.
    fn trial(&self) -> bool {
        true
    }

    /// As [`CallHook::before`] and `after` do nothing alone.
    fn resting(&self) -> bool {
        lock(&self.st).want <= 1
            && !VERSUS.load(std::sync::atomic::Ordering::Relaxed)
            && self.swapped.is_empty()
            && self.cam_saved.is_none()
            && self.msg_saved.is_empty()
    }

    fn trial_begin(&mut self) {
        let st = lock(&self.st).clone();
        self.trial = Some(Box::new((st, self.talk_seen)));
    }

    fn trial_end(&mut self) {
        let Some(t) = self.trial.take() else { return };
        let (st, talk) = *t;
        {
            let mut now = lock(&self.st);
            let views = std::mem::take(&mut now.views);
            *now = st;
            now.live_views = views;
        }
        self.talk_seen = talk;
        // A trial starts between two steps, where nothing is swapped, and
        // the memory these would put back is already undone.
        self.swapped.clear();
        self.cam_saved = None;
        self.msg_saved.clear();
        self.note_outer();
    }

    fn addrs(&self) -> Vec<u32> {
        vec![AREA_INIT, PLAYER_MOVE, CAM_MOVE, EM_MAIN, EM_RECALC, PL_MAIN, PL_AFTER, PL_RECALC, GET_PL, PL_MOVE_DIE, PL_LIFE_SET, CHECK_ROUND_ITEMS, MSG_QUEUE_MOVE]
    }

    fn before(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
        let (want, away) = {
            let st = lock(&self.st);
            (st.want, st.away)
        };
        AWAY.store(if want > 1 { away } else { 0 }, std::sync::atomic::Ordering::Relaxed);
        // (Alone in a team fight, a fall waits for the round's end too.)
        if want <= 1 && !(call.addr == PL_MOVE_DIE && VERSUS.load(std::sync::atomic::Ordering::Relaxed)) {
            return;
        }
        let g = cx.guest();
        match call.addr {
            AREA_INIT => self.before_area(g),
            // Nobody joins in a trial: that makes a player.
            PLAYER_MOVE if self.trial.is_some() => {}
            PLAYER_MOVE => self.join(g),
            CAM_MOVE => self.camera_in(g),
            GET_PL => self.redirect_get_pl(g, call),
            PL_LIFE_SET => {
                // A player who is away takes no damage.
                let away = lock(&self.st).away;
                let this = call.int.first().copied().unwrap_or(0) as u32;
                if away != 0 && (call.int.get(1).copied().unwrap_or(0) as i32) < 0 && real_players(g).iter().enumerate().any(|(k, &w)| w != 0 && w == this && away & 1 << k != 0) {
                    call.int[1] = 0;
                }
            }
            PL_MOVE_DIE => {
                let pl = call.int.first().copied().unwrap_or(0) as u32;
                if self.die_tick(g, pl) {
                    call.ret = Some((0, sor_ps2::Ps2F32::ZERO));
                }
            }
            MSG_QUEUE_MOVE => self.msg_pads_in(g),
            _ => self.swap_in(g, call),
        }
    }

    fn after(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
        if lock(&self.st).want <= 1 && self.swapped.is_empty() && self.cam_saved.is_none() && self.msg_saved.is_empty() {
            return;
        }
        let g = cx.guest();
        match call.addr {
            AREA_INIT => self.after_area(g),
            CAM_MOVE => self.camera_out(g),
            PLAYER_MOVE | GET_PL | PL_MOVE_DIE | PL_LIFE_SET => {}
            MSG_QUEUE_MOVE => self.msg_pads_out(g),
            _ => self.swap_out(g),
        }
    }
}

/// Installs the hook; the returned handle arms it (`want`) and reads back.
pub fn install(m: &mut crate::Machine) -> Handle {
    let st: Handle = Default::default();
    let set = m
        .hooks
        .get_or_insert_with(|| Box::new(crate::hooks::Hooks::new()));
    set.add(Box::new(CoopHooks { st: st.clone(), swapped: Vec::new(), cam_saved: None, talk_seen: None, msg_saved: Vec::new(), trial: None }));
    st
}
