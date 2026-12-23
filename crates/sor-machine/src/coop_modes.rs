//! Co-op modes on top of the game's arena fights.
//!
//! - Survive Together (`Mode::Waves`): an arena fight that never runs
//!   out. When the arena script asks whether a team is all dead
//!   (`classCOLOSSEUM::all_die_check`) and the answer would be yes, a new,
//!   bigger wave of the fight's own gladiators walks in instead (made by
//!   the same `classENEMY_MAN::character_set` call the fight used, as the
//!   more-enemies module does), and the answer is no. The run ends when
//!   both players are down (the game's own game over).
//! - Off: nothing is touched.

use std::sync::{Arc, Mutex};

use crate::enemies::{self, CHARACTER_SET};
use crate::hooks::{Call, CallHook, HookCx};
use sor_ps2::Ps2F32;
use sor_sim::guest::Guest;

/// `classCOLOSSEUM::all_die_check(team)`: 1 when that team is all dead.
pub const ALL_DIE_CHECK: u32 = 0x0036_e190;
/// `classCOLOSSEUM::all_kill_check(team)`.
pub const ALL_KILL_CHECK: u32 = 0x0036_e210;
/// `classENEMY_MAN::scene_die_cnt_get(team)`: fallen so far. Arena
/// scripts end a fight when it equals `scene_set_num_get`.
pub const SCENE_DIE_CNT_GET: u32 = 0x001d_3420;
/// `classWORK_MAN::player_move`: once a frame while playing.
const PLAYER_MOVE: u32 = 0x0016_e870;
/// `classAREA::area_init`: a new area (or the same one again after a
/// Continue): the fight's placements and the wave count start over.
const AREA_INIT: u32 = 0x001e_7250;
/// Rounds to take a Fight Each Other match.
pub const ROUNDS_TO_WIN: u8 = 3;
/// Frames between a knock-out and the next round (the loser lies down).
pub const ROUND_GAP: u32 = 180;
/// ...and after a match is won (the banner stays up).
pub const MATCH_GAP: u32 = 300;
/// Players start a round this far from the middle of the ring (P1 at the
/// game's own start spot, the others around it).
const VERSUS_RING: f32 = 130.0;
/// Breather between waves (frames).
pub const WAVE_GAP: u32 = 180;
const EM_SET_POS: u32 = 0x390;
const EM_FILE_ID: u32 = 0x12;
const PLAYER: u32 = 0x004e_6e60;
/// `classHIT_MAN::hit_check`: once a frame, tests every pair in the hit
/// queue whose groups the relation table says can touch.
pub const HIT_CHECK: u32 = 0x0017_2af0;
/// `classCHARACTER::mChar_group` (team) and `mHit_enable_char_group`
/// (bit per team this character's weapon may hit; checked by
/// `classHIT_MAN::rel_weapon_enable_check` 0x1723c0).
const TEAM: u32 = 0x450;
const HIT_MASK: u32 = 0x451;
/// `classLOCKON_MAN::lockon_check_auto` / `lockon_check_manual`: the
/// player's lock-on search (seeker = int[1]). A candidate counts only when
/// seeker `mLock_mask` +0x452 has bit `mLock_group` +0x450 of the target.
pub const LOCK_AUTO: u32 = 0x0017_5a90;
pub const LOCK_MANUAL: u32 = 0x0017_5dc0;
const LOCK_MASK: u32 = 0x452;
/// `classLOCKON_MAN` (queue counts +0, read queue +2, queues of 64
/// `LOCKON_WORK_QUE` {class, work} at +8, 0x200 apart).
const LOCKON_MAN: u32 = 0x004e_7080;
/// `LOCKON_WORK::mRange` (f32; enemies 3000, players 0).
const LOCK_RANGE: u32 = 0x30;
/// 3000.0, the arena gladiators' lock range.
const PLAYER_LOCK_RANGE: u32 = 0x453b_8000;
/// `LOCKON_WORK::mPos` y.
const LOCK_POS_Y: u32 = 0x14;
/// `classOBJ_MODEL::mHeight` (f32).
const OBJ_HEIGHT: u32 = 0x300;


/// Team Fights are on (kept as [`crate::coop::VERSUS`] is).
pub static TEAMS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    #[default]
    Off,
    /// Survive Together.
    Waves,
    /// Fight Each Other.
    Versus,
    /// Team Fights: the rounds are `crate::team_fights`'s.
    Teams,
}

/// One gladiator as the fight placed it: the call that made it.
#[derive(Debug, Clone)]
struct Placed {
    int: Vec<u64>,
    float: Vec<Ps2F32>,
    pos: [Ps2F32; 3],
    file_id: u8,
}

#[derive(Debug, Clone, Default)]
pub struct ModeState {
    pub mode: Mode,
    /// Waves cleared so far (0 during the fight's own first wave).
    pub wave: u32,
    /// Gladiators the waves added.
    pub spawned: u32,
    /// Most gladiators up at once.
    pub max_alive: u8,
    pub log: Vec<String>,
    placed: Vec<Placed>,
    /// Frames since the field was found empty.
    quiet: u32,
    /// Fight Each Other: rounds won this match, per player.
    pub score: [u8; 4],
    /// Players in the fight (2..4) once it began.
    pub fighters: u8,
    /// Round being fought (1 = first).
    pub round: u32,
    /// Last round's result: Some(Some(p)) player p (0..3) won, Some(None)
    /// the last ones fell together. Shown until the next round starts.
    pub round_result: Option<Option<u8>>,
    /// Player (0..3) who just took the match (first to `ROUNDS_TO_WIN`).
    pub match_winner: Option<u8>,
    /// Matches won, per player (since the mode started).
    pub matches: [u32; 4],
    /// Frames left before the next round (0 = fighting).
    pub pause: u32,
    /// Headless tests: P1's swings always reach P2.
    pub test_reach: bool,
    /// Where the players stand at the start of a round (P1..P4).
    start: Option<[[Ps2F32; 3]; 4]>,
    /// Waves: the next wave waits while set (Gladiator's Trial picks).
    pub hold: bool,
    /// Waves: gladiators per wave in percent of the usual (0 = 100; the
    /// arena mix's "twice the gladiators").
    pub size_pct: u16,
    /// Waves: a new area keeps the wave count (the arena mix moves the
    /// run to another place between waves).
    pub carry: bool,
}

impl ModeState {
    /// Back to Off, nothing remembered.
    pub fn reset(&mut self) {
        let max_alive = self.max_alive;
        *self = ModeState { max_alive, ..Default::default() };
    }

    /// Gladiators in wave `w` (1 = the first added wave): one more each
    /// wave over the fight's own count.
    pub fn wave_size(base: usize, w: u32) -> usize {
        base + w as usize
    }

    /// Waves: the fight's own gladiators were seen (waves can follow).
    pub fn fight_started(&self) -> bool {
        !self.placed.is_empty()
    }
}

pub type ModeHandle = Arc<Mutex<ModeState>>;

fn lock(h: &ModeHandle) -> std::sync::MutexGuard<'_, ModeState> {
    h.lock().unwrap_or_else(|e| e.into_inner())
}

/// The modes' state, for other modules (the Trial).
pub fn lock_pub(h: &ModeHandle) -> std::sync::MutexGuard<'_, ModeState> {
    lock(h)
}

fn read_vec(g: &mut dyn Guest, a: u32) -> [Ps2F32; 3] {
    [g.read_f32(a), g.read_f32(a + 4), g.read_f32(a + 8)]
}

struct LockSave {
    seeker: u32,
    mask: u8,
    /// (LOCKON_WORK, mRange bits, mPos y bits) of the other players.
    ranges: Vec<(u32, u32, u32)>,
}

struct ModeHooks {
    st: ModeHandle,
    /// Players' hit masks changed for the running hit_check.
    saved_mask: Vec<(u32, u8)>,
    /// Seeker's lock mask and the other players' lock ranges changed for
    /// the running lock-on search (None: nothing changed).
    saved_lock: Vec<Option<LockSave>>,
}

impl ModeHooks {
    fn next_wave(&mut self, g: &mut dyn Guest) -> bool {
        // Spawned straight from here (no game caller): not recorded.
        let (placed, wave, cap) = {
            let s = lock(&self.st);
            (s.placed.clone(), s.wave + 1, s.max_alive.max(1))
        };
        if placed.is_empty() {
            return false;
        }
        let pct = match lock(&self.st).size_pct {
            0 => 100,
            p => p as usize,
        };
        let n = ModeState::wave_size(placed.len(), wave) * pct / 100;
        let cap = (cap as usize * pct / 100).clamp(cap as usize, 24);
        let pl = g.read_u32(PLAYER);
        let player = (pl != 0).then(|| read_vec(g, pl + 0x90));
        let mut made = 0u32;
        for k in 0..n {
            if enemies::alive(g) >= cap {
                break;
            }
            let p = &placed[k % placed.len()];
            let (w, _) = g.call(CHARACTER_SET, &p.int, &p.float);
            let w = w as u32;
            if w == 0 {
                break;
            }
            let at = enemies::spot(p.pos, player, (k / placed.len()) as u32 * 3, 70.0);
            for (i, v) in at.iter().enumerate() {
                g.write_f32(w + EM_SET_POS + 4 * i as u32, *v);
            }
            g.write_u8(w + EM_FILE_ID, p.file_id);
            made += 1;
        }
        let mut s = lock(&self.st);
        if made == 0 {
            return false;
        }
        s.wave = wave;
        s.spawned += made;
        s.log.push(format!("WAVES wave {wave}: {made} gladiators"));
        true
    }
}

/// Fight Each Other: whether the round is over, and who won it (`None`:
/// both fell at once). Those who dropped out of an online game (`away`, a
/// bit each) do not count: they take no damage, so the round would never
/// end. Alone, nobody fights.
fn round_over(down: &[bool], away: u8) -> Option<Option<u8>> {
    let here = (0..down.len()).filter(|&k| away & 1 << k == 0);
    let mut standing = here.clone().filter(|&k| !down[k]);
    let first = standing.next();
    (here.count() > 1 && standing.next().is_none()).then_some(first.map(|k| k as u8))
}

impl ModeHooks {
    /// Fight Each Other, once a frame: a player down ends the round; after
    /// a pause both stand up again at full life, back at their marks.
    fn versus_frame(&mut self, g: &mut dyn Guest) {
        let p: Vec<u32> = (0..4).map(|k| g.read_u32(PLAYER + 4 * k)).collect();
        let n = p.iter().take_while(|&&w| w != 0).count();
        if n < 2 {
            return;
        }
        let mut s = lock(&self.st);
        if s.start.is_none() || (s.fighters as usize) < n {
            // The fight begins (or a player dropped in): marks around a
            // ring, player 1's spot first; everyone to their mark.
            let a = read_vec(g, p[0] + 0x90);
            let (cx, cz) = (a[0].to_f64() as f32 - VERSUS_RING, a[2].to_f64() as f32);
            let mut marks = [a; 4];
            for (k, m) in marks.iter_mut().enumerate().take(n) {
                let t = std::f32::consts::TAU * k as f32 / n as f32;
                m[0] = Ps2F32::from_f32_bits(cx + VERSUS_RING * t.cos());
                m[2] = Ps2F32::from_f32_bits(cz + VERSUS_RING * t.sin());
            }
            let fresh = s.start.is_none();
            s.start = Some(marks);
            s.fighters = n as u8;
            if fresh {
                s.round = 1;
            }
            drop(s);
            for k in 1..n {
                crate::coop::put(g, p[k], marks[k]);
            }
            return;
        }
        if s.pause > 0 {
            s.pause -= 1;
            if s.pause > 0 {
                return;
            }
            // Next round.
            let start = s.start.expect("start");
            if s.match_winner.take().is_some() {
                s.score = [0; 4];
                s.round = 0;
            }
            s.round += 1;
            s.round_result = None;
            let round = s.round;
            s.log.push(format!("VERSUS round {round}"));
            drop(s);
            for (k, &w) in p.iter().enumerate().take(n) {
                let max = g.read_i16(w + 0x380);
                crate::coop::stand_up(g, w, max.max(1));
                crate::coop::put(g, w, start[k]);
            }
            return;
        }
        let down: Vec<bool> = p[..n].iter().map(|&w| crate::coop::is_down(g, w)).collect();
        let Some(winner) = round_over(&down, crate::coop::AWAY.load(std::sync::atomic::Ordering::Relaxed)) else {
            return;
        };
        if let Some(w) = winner {
            s.score[w as usize] += 1;
            if s.score[w as usize] >= ROUNDS_TO_WIN {
                s.match_winner = Some(w);
                s.matches[w as usize] += 1;
            }
        }
        s.round_result = Some(winner);
        s.pause = if s.match_winner.is_some() { MATCH_GAP } else { ROUND_GAP };
        let (r, sc, mw) = (s.round, s.score, s.match_winner);
        s.log.push(format!("VERSUS round {r} winner {winner:?} score {sc:?} match {mw:?}"));
    }
}

impl CallHook for ModeHooks {
    fn name(&self) -> &str {
        "coop modes"
    }

    fn net_save(&self, w: &mut sor_platform::Writer) -> bool {
        let s = lock(&self.st);
        w.u8(s.mode as u8);
        w.u32(s.wave);
        w.u32(s.spawned);
        w.u8(s.max_alive);
        w.len(s.placed.len());
        for p in &s.placed {
            w.len(p.int.len());
            for v in &p.int {
                w.u64(*v);
            }
            w.len(p.float.len());
            for v in &p.float {
                w.u32(v.to_bits());
            }
            for v in &p.pos {
                w.u32(v.to_bits());
            }
            w.u8(p.file_id);
        }
        w.u32(s.quiet);
        for v in s.score {
            w.u8(v);
        }
        w.u8(s.fighters);
        w.u32(s.round);
        w.u8(match s.round_result {
            None => 0,
            Some(None) => 1,
            Some(Some(p)) => 2 + p,
        });
        w.u8(s.match_winner.map_or(0xff, |p| p));
        for v in s.matches {
            w.u32(v);
        }
        w.u32(s.pause);
        w.bool(s.start.is_some());
        for p in s.start.unwrap_or_default() {
            for v in p {
                w.u32(v.to_bits());
            }
        }
        w.bool(s.hold);
        w.u16(s.size_pct);
        w.bool(s.carry);
        true
    }

    fn net_load(&mut self, r: &mut sor_platform::Reader<'_>) -> Result<(), sor_platform::SnapError> {
        let f = |r: &mut sor_platform::Reader<'_>| r.u32().map(Ps2F32::from_bits);
        let mode = match r.u8()? {
            1 => Mode::Waves,
            2 => Mode::Versus,
            3 => Mode::Teams,
            _ => Mode::Off,
        };
        let (wave, spawned, max_alive) = (r.u32()?, r.u32()?, r.u8()?);
        let n = r.len(4096)?;
        let mut placed = Vec::with_capacity(n);
        for _ in 0..n {
            let k = r.len(64)?;
            let mut int = Vec::with_capacity(k);
            for _ in 0..k {
                int.push(r.u64()?);
            }
            let k = r.len(64)?;
            let mut float = Vec::with_capacity(k);
            for _ in 0..k {
                float.push(f(r)?);
            }
            let pos = [f(r)?, f(r)?, f(r)?];
            placed.push(Placed { int, float, pos, file_id: r.u8()? });
        }
        let quiet = r.u32()?;
        let score = [r.u8()?, r.u8()?, r.u8()?, r.u8()?];
        let (fighters, round) = (r.u8()?, r.u32()?);
        let round_result = match r.u8()? {
            0 => None,
            1 => Some(None),
            p => Some(Some(p - 2)),
        };
        let match_winner = match r.u8()? {
            0xff => None,
            p => Some(p),
        };
        let matches = [r.u32()?, r.u32()?, r.u32()?, r.u32()?];
        let pause = r.u32()?;
        let has_start = r.bool()?;
        let mut start = [[Ps2F32::from_bits(0); 3]; 4];
        for p in &mut start {
            for v in p {
                *v = f(r)?;
            }
        }
        let (hold, size_pct, carry) = (r.bool()?, r.u16()?, r.bool()?);
        let mut s = lock(&self.st);
        let log = std::mem::take(&mut s.log);
        let test_reach = s.test_reach;
        *s = ModeState {
            mode, wave, spawned, max_alive, log, placed, quiet, score, fighters, round, round_result, match_winner, matches, pause, test_reach,
            start: has_start.then_some(start),
            hold,
            size_pct,
            carry,
        };
        Ok(())
    }

    fn rewind_save(&self) -> Option<Box<dyn std::any::Any + Send>> {
        let mut s = lock(&self.st).clone();
        s.log = Vec::new();
        Some(Box::new(s))
    }

    fn rewind_load(&mut self, state: &(dyn std::any::Any + Send)) {
        if let Some(s) = state.downcast_ref::<ModeState>() {
            let mut st = lock(&self.st);
            let log = std::mem::take(&mut st.log);
            let test_reach = st.test_reach;
            *st = ModeState { log, test_reach, ..s.clone() };
        }
    }

    fn addrs(&self) -> Vec<u32> {
        vec![CHARACTER_SET, ALL_DIE_CHECK, ALL_KILL_CHECK, SCENE_DIE_CNT_GET, PLAYER_MOVE, AREA_INIT, HIT_CHECK, LOCK_AUTO, LOCK_MANUAL]
    }

    fn before(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
        let mode = lock(&self.st).mode;
        TEAMS.store(mode == Mode::Teams, std::sync::atomic::Ordering::Relaxed);
        crate::coop::VERSUS.store(matches!(mode, Mode::Versus | Mode::Teams), std::sync::atomic::Ordering::Relaxed);
        if mode == Mode::Versus && call.addr == PLAYER_MOVE {
            self.versus_frame(cx.guest());
            return;
        }
        if mode == Mode::Versus && call.addr == AREA_INIT {
            let mut s = lock(&self.st);
            s.start = None;
            s.pause = 0;
            s.round_result = None;
            return;
        }
        if mode == Mode::Versus && call.addr == CHARACTER_SET {
            // Fight Each Other: the arena stays empty (the fight's own
            // gladiators are never made; the game checks for none).
            if matches!(call.caller, enemies::ENEMY_SET_BY_FILE | enemies::APPEND_CHARACTER_SET) {
                call.ret = Some((0, Ps2F32::ZERO));
            }
            return;
        }
        if call.addr == LOCK_AUTO || call.addr == LOCK_MANUAL {
            // Fight Each Other: a player's lock-on may pick the other
            // players (their team bit added for this search only; the game
            // already skips the seeker itself). Put back in after().
            // Team Fights: the masks are right already (the other team's bit
            // is on), only the ranges are needed.
            if !matches!(mode, Mode::Versus | Mode::Teams) {
                return;
            }
            let g = cx.guest();
            let seeker = call.int[1] as u32;
            let players: Vec<u32> = crate::coop::real_players(g).into_iter().filter(|&w| w != 0).collect();
            if seeker == 0 || !players.contains(&seeker) {
                self.saved_lock.push(None);
                return;
            }
            let mask = g.read_u8(seeker + LOCK_MASK);
            let team = g.read_u8(seeker + TEAM) & 7;
            if mode == Mode::Versus {
                g.write_u8(seeker + LOCK_MASK, mask | 1 << team);
            }
            // Players enter the queue with lock range 0 (nobody targets
            // them in the original game): give them an enemy's range.
            let mut ranges = Vec::new();
            let q = (g.read_u8(LOCKON_MAN + 2) & 1) as u32;
            let n = (g.read_u8(LOCKON_MAN + q) as u32).min(64);
            for i in 0..n {
                let lk = g.read_u32(LOCKON_MAN + 8 + q * 0x200 + i * 8 + 4);
                if lk == 0 || ranges.iter().any(|&(w, _, _)| w == lk) {
                    continue;
                }
                let model = g.read_u32(lk + 4);
                if model != seeker && players.contains(&model) {
                    ranges.push((lk, g.read_u32(lk + LOCK_RANGE), g.read_u32(lk + LOCK_POS_Y)));
                    g.write_u32(lk + LOCK_RANGE, PLAYER_LOCK_RANGE);
                    // Their lock point sits at the feet, so the game's
                    // line-of-sight test hits the floor: aim at the chest
                    // (the height the seeker looks from).
                    let y = g.read_f32(model + 0x94) + Ps2F32::from_bits(0x3f73_3333) * g.read_f32(model + OBJ_HEIGHT);
                    g.write_f32(lk + LOCK_POS_Y, y);
                }
            }
            self.saved_lock.push(Some(LockSave { seeker, mask, ranges }));
            return;
        }
        if mode == Mode::Versus && call.addr == HIT_CHECK {
            // For this one call each player may hit its own team, so the
            // players' weapons can touch each other. The game's own check
            // still skips a weapon's own owner. Put back in after().
            let g = cx.guest();
            self.saved_mask.clear();
            for s in 0..4 {
                let w = g.read_u32(PLAYER + 4 * s);
                if w == 0 {
                    continue;
                }
                let mask = g.read_u8(w + HIT_MASK);
                self.saved_mask.push((w, mask));
                let team = g.read_u8(w + TEAM) & 7;
                g.write_u8(w + HIT_MASK, mask | 1 << team);
            }
            if lock(&self.st).test_reach {
                // Headless tests only: P2's body is wherever P1's swinging
                // weapon is (no aiming with scripted buttons).
                let (p1, p2) = (g.read_u32(PLAYER), g.read_u32(PLAYER + 4));
                let (mut wep, mut body) = (0, 0);
                for i in 0..48u32 {
                    let w = g.read_u32(0x4e6e80 + i * 8 + 4);
                    if w == 0 { continue; }
                    if matches!(g.read_u8(w + 2), 2 | 7) && g.read_u32(w + 0x60) == p1 && g.read_u64(w + 0x70) & 1 << 40 != 0 { wep = w; }
                    if g.read_u8(w + 2) == 0 && g.read_u32(w + 0x60) == p2 { body = w; }
                }
                if wep != 0 && body != 0 {
                    for k in 0..32u32 { let b = g.read_u8(wep + 0x20 + k); g.write_u8(body + 0x20 + k, b); }
                }
            }
            return;
        }
        if mode != Mode::Waves {
            return;
        }
        if call.addr == CHARACTER_SET && call.caller == enemies::APPEND_CHARACTER_SET {
            // No reinforcements in a wave run: the arena sets them behind a
            // gate (area 071: in the tunnel past the portcullis) that its
            // script opens only once it sees the fight end, which here it
            // never does. They would stand behind the bars for good, so the
            // field is never clear and the next wave never comes. The waves
            // take their place (the game checks for none, as in Versus).
            call.ret = Some((0, Ps2F32::ZERO));
            return;
        }
        if call.addr == AREA_INIT {
            // Continue after Game Over reloads the game's continue copy,
            // which a run begun from the title only has from New Game: it
            // would go to the story's start (its first area and movie).
            // Keep this arena's instead, as the arena maker does.
            crate::arena_maker::continue_here(cx.guest());
            let mut s = lock(&self.st);
            s.placed.clear();
            // The arena mix's move keeps the run's count (once: a Continue
            // later starts again).
            if !std::mem::take(&mut s.carry) {
                s.wave = 0;
            }
            s.quiet = 0;
            return;
        }
        if call.addr != PLAYER_MOVE {
            return;
        }
        // Once a frame: the field empty for WAVE_GAP frames -> next wave.
        let g = cx.guest();
        let empty = enemies::alive(g) == 0;
        let due = {
            let mut s = lock(&self.st);
            if s.placed.is_empty() || !empty || s.hold {
                s.quiet = 0;
                false
            } else {
                s.quiet += 1;
                s.quiet >= WAVE_GAP
            }
        };
        if due {
            lock(&self.st).quiet = 0;
            self.next_wave(g);
        }
    }

    fn after(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
        if call.addr == LOCK_AUTO || call.addr == LOCK_MANUAL {
            if let Some(Some(sv)) = self.saved_lock.pop() {
                let g = cx.guest();
                g.write_u8(sv.seeker + LOCK_MASK, sv.mask);
                for (lk, r, y) in sv.ranges.into_iter().rev() {
                    g.write_u32(lk + LOCK_RANGE, r);
                    g.write_u32(lk + LOCK_POS_Y, y);
                }
            }
            return;
        }
        if call.addr == HIT_CHECK {
            let g = cx.guest();
            for (w, mask) in self.saved_mask.drain(..) {
                g.write_u8(w + HIT_MASK, mask);
            }
            return;
        }
        if lock(&self.st).mode != Mode::Waves {
            return;
        }
        match call.addr {
            CHARACTER_SET => {
                // The fight's own placements (not the waves' calls, which
                // run from this hook with no game caller in between).
                if !matches!(call.caller, enemies::ENEMY_SET_BY_FILE | enemies::APPEND_CHARACTER_SET) {
                    return;
                }
                let w = call.ret.map_or(0, |r| r.0 as u32);
                let g = cx.guest();
                if w == 0 || !enemies::copyable(g, w, call.int.get(5).copied().unwrap_or(u64::MAX) as i32) {
                    return;
                }
                let p = Placed { int: call.int.clone(), float: call.float.clone(), pos: read_vec(g, w + EM_SET_POS), file_id: g.read_u8(w + EM_FILE_ID) };
                let mut s = lock(&self.st);
                s.log.push(format!("WAVES placed {w:x} args {:x?}", &p.int));
                s.placed.push(p);
            }
            // The arena script never sees the field cleared: the waves
            // go on until both players are down.
            ALL_DIE_CHECK | ALL_KILL_CHECK => call.ret = Some((0, Ps2F32::ZERO)),
            SCENE_DIE_CNT_GET => {
                if !lock(&self.st).placed.is_empty() {
                    let r = call.ret.map_or(0, |r| r.0) as i32;
                    call.ret = Some(((r - 1) as i64 as u64, Ps2F32::ZERO));
                }
            }
            _ => {}
        }
    }
}

/// Installs the hook (mode Off: does nothing).
pub fn install(m: &mut crate::Machine) -> ModeHandle {
    let st: ModeHandle = Arc::new(Mutex::new(ModeState { max_alive: 12, ..Default::default() }));
    m.hooks
        .get_or_insert_with(|| Box::new(crate::hooks::Hooks::new()))
        .add(Box::new(ModeHooks { st: st.clone(), saved_mask: Vec::new(), saved_lock: Vec::new() }));
    st
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounds_without_those_who_left() {
        let (up, down) = (false, true);
        assert_eq!(round_over(&[up, up, up], 0), None);
        assert_eq!(round_over(&[up, down, up], 0), None);
        assert_eq!(round_over(&[up, down, down], 0), Some(Some(0)));
        assert_eq!(round_over(&[down, down], 0), Some(None));
        // Player 3 has left, standing where they stood.
        assert_eq!(round_over(&[up, up, up], 0b100), None);
        assert_eq!(round_over(&[down, up, up], 0b100), Some(Some(1)));
        // The first host has left.
        assert_eq!(round_over(&[up, up, down], 0b001), Some(Some(1)));
        // Everyone else has left: no rounds alone.
        assert_eq!(round_over(&[up, up, up], 0b110), None);
    }
}
