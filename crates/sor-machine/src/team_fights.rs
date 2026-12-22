//! Team Fights: two teams in one arena, Red against Blue. Players stand on
//! either side and computer gladiators fill the empty places, so the sides
//! are always even in number. The last team with someone standing takes the
//! round; first to [`ROUNDS_TO_WIN`] takes the match, then a new match
//! begins.
//!
//! The gladiators are the game's own, made as the Arena Maker makes them
//! ([`crate::arena_maker::make_fighter`]), with the game's own teams: Red
//! is character group 0 (the players' and their allies'), Blue group 1
//! (the enemies'). A blue player is moved to group 1. A character's hit
//! mask and target mask only name the other group, so nobody hits their
//! own side and the computer picks its targets by itself.
//!
//! `coop_modes` in [`crate::coop_modes::Mode::Teams`] does what Fight Each
//! Other needs too: a downed player stays down until the round is over
//! (nobody revives them, no game over), and players can be locked on to.
//!
//! Off (the default): nothing is touched.

use std::sync::{Arc, Mutex};

use crate::arena_catalog::{self, Tables};
use crate::arena_file::{Fighter, Item, Side, Spot, What};
use crate::arena_maker::{self, Loaded, Place, COLOSSEUM, PLACES};
use crate::enemies::{self, CHARACTER_SET};
use crate::hooks::{Call, CallHook, HookCx};
use sor_ps2::Ps2F32;
use sor_sim::guest::Guest;

pub const TICKS: u32 = 60;
/// Rounds to take a match.
pub const ROUNDS_TO_WIN: u8 = 3;
/// A round is decided at the latest after this long.
pub const ROUND_TICKS: u32 = 150 * TICKS;
/// A computer fighter's life, the same for all (a player has 2048). The
/// game's own (840 to 1280 by body) makes rounds drag and sides uneven.
const FIGHTER_LIFE: i16 = 400;
/// A round is over this soon after the last player has fallen (the
/// computer fighters may finish it before).
const NO_PLAYERS_TICKS: u32 = 20 * TICKS;
/// Fighters a side.
pub const MIN_SIZE: u8 = 1;
pub const MAX_SIZE: u8 = 6;
pub const DEFAULT_SIZE: u8 = 4;
/// From walking in to the first round.
const OPENING: u32 = 90;
/// Between a round and the next, and after a match.
const ROUND_GAP: u32 = 4 * TICKS;
const MATCH_GAP: u32 = 7 * TICKS;
/// From clearing the field to the new fighters (the game frees the old
/// ones meanwhile).
const CLEAR: u32 = 12;

pub const RED: u8 = 0;
pub const BLUE: u8 = 1;
pub const TEAM_NAMES: [&str; 2] = ["Red", "Blue"];
/// Team colours (armour, marks, score).
pub const TEAM_RGB: [[f32; 3]; 2] = [[0.88, 0.16, 0.14], [0.16, 0.42, 1.0]];

/// `classCOLOSSEUM`: time left of the line-up before the fight.
const LINE_UP: u32 = 0x14;
const PLAYER_MOVE: u32 = 0x0016_e870;
const AREA_INIT: u32 = 0x001e_7250;
const WEP_SET_BY_FILE: u32 = 0x0030_86c0;
const UNIT_SET: u32 = 0x001d_6110;
const ROUND_GOAL: u32 = 0x001f_e3c0;
const AREA_NO: u32 = 0x004b_e2e8;

/// `classCHARACTER`: team, teams its weapons hit, teams it targets.
pub const GROUP: u32 = 0x450;
const HIT_MASK: u32 = 0x451;
pub const LOCK_MASK: u32 = 0x452;
const LIFE_MAX: u32 = 0x380;
const LIFE: u32 = 0x382;
const TURN: u32 = 0xb2;
const POS: u32 = 0x90;

/// `classEM_CONTROLLER::target_recalc`: a computer fighter back from
/// something else looks for its last target's side again. For group 0 that
/// is always "the player", here maybe one of its own.
const TARGET_RECALC: u32 = 0x0023_5010;
/// `classEM_CONTROLLER`: whose it is, whom it is after.
const CTRL_OWNER: u32 = 0x640;
const CTRL_TARGET: u32 = 0x69c;
/// `classEMNPC_CORE`: its controller.
const CTRL: u32 = 0xa00;

/// The open ground of a place: middle, floor height and clear radius
/// (measured from the game's own collision, `arena_ground`).
#[derive(Debug, Clone, Copy)]
struct Field {
    area: u16,
    at: [f32; 3],
    r: f32,
}

const FIELDS: [Field; 6] = [
    Field { area: 0x71, at: [2943.0, 0.0, -2578.0], r: 540.0 },
    Field { area: 0x72, at: [3623.0, 0.0, -4018.0], r: 780.0 },
    Field { area: 0x73, at: [3683.0, 0.0, -3338.0], r: 380.0 },
    Field { area: 0x76, at: [3075.0, 0.0, -2430.0], r: 380.0 },
    Field { area: 0x107, at: [2945.0, -301.0, -214.0], r: 700.0 },
    Field { area: 0x103, at: [845.0, -301.0, -1154.0], r: 700.0 },
];

impl Field {
    /// Where fighter `i` of `n` on `team` starts: the teams face each other
    /// across the field, each in a line. `back`: steps behind the line.
    fn spot(&self, team: u8, i: usize, n: usize, back: f32) -> Spot {
        let side = if team == RED { -1.0 } else { 1.0 };
        let gap = (self.r * 0.2).min(95.0);
        let away = (self.r * 0.62).min(400.0) + back;
        let along = (i as f32 - (n as f32 - 1.0) / 2.0) * gap;
        Spot { at: [self.at[0] + side * away, self.at[1], self.at[2] + along], turn: if team == RED { 1024 } else { -1024 } }
    }
}

/// Weapons for the computer fighters, by place in the line: right and left
/// hand. Both teams get the same, so the sides are even.
const ARMS: [(u8, Option<u8>); 6] = [(0, Some(48)), (2, None), (3, None), (1, Some(48)), (4, None), (10, None)];
/// Bodies in the same way (what the place has loaded of them).
const BODIES: [u8; 4] = [1, 0x0b, 2, 3];
/// Weapons lying behind each team at the start of a round.
const RACK: [u8; 6] = [0, 2, 48, 3, 4, 1];
const RACK_SIZE: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Phase {
    /// Walking in.
    #[default]
    Opening,
    /// The field is being cleared for a round.
    Clear,
    Fight,
    /// A round (or the match) is decided.
    Over,
}

#[derive(Debug, Clone, Default)]
pub struct TeamState {
    pub on: bool,
    /// The place (`arena_maker::PLACES` index).
    pub place: u8,
    /// Fighters a side (a side with more players has that many).
    pub size: u8,
    /// Each player's team.
    pub team: [u8; 4],
    pub phase: Phase,
    /// Round being fought (1 = first).
    pub round: u32,
    /// Rounds won this match, and matches won.
    pub score: [u8; 2],
    pub matches: [u32; 2],
    /// Last round: Some(Some(t)) team t won, Some(None) nobody.
    pub result: Option<Option<u8>>,
    pub match_winner: Option<u8>,
    /// Ticks in this phase.
    pub clock: u32,
    /// Ticks left in the round.
    pub left: u32,
    /// Fighters standing, players included.
    pub standing: [u8; 2],
    /// Computer fighters: (work, team).
    pub made: Vec<(u32, u8)>,
    tables: Option<Arc<Tables>>,
    loaded: Loaded,
    /// Tests: a fighter of this team falls every so many ticks.
    pub test_slay: Option<(u8, u32)>,
    pub log: Vec<String>,
}

impl TeamState {
    pub fn start(&mut self, place: u8, size: u8, team: [u8; 4]) {
        *self = TeamState {
            on: true,
            place: place % PLACES.len() as u8,
            size: size.clamp(MIN_SIZE, MAX_SIZE),
            team: team.map(|t| t & 1),
            left: ROUND_TICKS,
            test_slay: self.test_slay,
            ..Default::default()
        };
    }

    pub fn stop(&mut self) {
        *self = TeamState { test_slay: self.test_slay, ..Default::default() };
    }

    pub fn place(&self) -> &'static Place {
        &PLACES[self.place as usize % PLACES.len()]
    }

    /// A new visit to the place: a new match.
    fn begin(&mut self) {
        let (place, size, team, matches, log) = (self.place, self.size, self.team, self.matches, std::mem::take(&mut self.log));
        self.start(place, size, team);
        (self.matches, self.log) = (matches, log);
    }

    /// Computer fighters each team needs, for these players in the game.
    pub fn fill(&self, players: &[bool; 4]) -> [usize; 2] {
        let have = |t: u8| (0..4).filter(|&k| players[k] && self.team[k] == t).count();
        let n = (self.size as usize).max(have(RED)).max(have(BLUE));
        [n - have(RED), n - have(BLUE)]
    }
}

pub type TeamHandle = Arc<Mutex<TeamState>>;

pub fn lock(h: &TeamHandle) -> std::sync::MutexGuard<'_, TeamState> {
    h.lock().unwrap_or_else(|e| e.into_inner())
}

/// Who takes the round, if it is decided: the team left standing, or at the
/// end of the time the one with more fighters up, then with more life left.
pub fn decide(standing: [u8; 2], life: [i64; 2], time_up: bool) -> Option<Option<u8>> {
    use std::cmp::Ordering::*;
    match (standing[0], standing[1]) {
        (0, 0) => Some(None),
        (_, 0) => Some(Some(RED)),
        (0, _) => Some(Some(BLUE)),
        _ if !time_up => None,
        (r, b) => Some(match r.cmp(&b).then(life[0].cmp(&life[1])) {
            Greater => Some(RED),
            Less => Some(BLUE),
            Equal => None,
        }),
    }
}

/// Computer fighter `i` of a team.
fn fighter(l: &Loaded, team: u8, i: usize, spot: Spot) -> Fighter {
    let has = |id: u8| l.weapons.contains(&id);
    let bodies: Vec<u8> = BODIES.into_iter().filter(|b| l.fighters.contains(b)).collect();
    let arms: Vec<(u8, Option<u8>)> = ARMS.into_iter().filter(|a| has(a.0)).collect();
    let (right, left) = if arms.is_empty() { (None, None) } else { (Some(arms[i % arms.len()].0), arms[i % arms.len()].1) };
    Fighter {
        body: bodies.get(i % bodies.len().max(1)).copied().unwrap_or(1),
        look: (i % 2) as u8 + 2 * team,
        right,
        left,
        // Worn gear takes the team's colour (`coop_look`).
        armour: [Some(54), Some(50), Some(51), None],
        side: if team == RED { Side::Ally } else { Side::Enemy },
        spot,
        ..Default::default()
    }
}

struct TeamHooks {
    st: TeamHandle,
}

impl TeamHooks {
    /// The team fight's place is the area loaded now.
    fn here(&self, g: &mut dyn Guest) -> bool {
        let s = lock(&self.st);
        s.on && g.read_u16(AREA_NO) == s.place().area
    }

    /// After `target_recalc` on `ctrl`: a player it picked is replaced by
    /// the nearest one of the other side.
    fn retarget(&self, g: &mut dyn Guest, ctrl: u32) {
        let (em, t) = (g.read_u32(ctrl + CTRL_OWNER), g.read_u32(ctrl + CTRL_TARGET));
        let players = crate::coop::real_players(g);
        let made = lock(&self.st).made.clone();
        if t != 0 && players.contains(&t) && made.iter().any(|m| m.0 == em) {
            let foe = nearest_foe(g, em, &players, &made);
            g.write_u32(ctrl + CTRL_TARGET, foe);
        }
    }

    fn frame(&mut self, g: &mut dyn Guest) {
        if !self.here(g) {
            return;
        }
        let mut s = lock(&self.st).clone();
        s.log.clear();
        // As in a made arena: the round's own rules would end the fight.
        for prog in [0x1c, 0x28] {
            g.write_u32(COLOSSEUM + prog, 0);
        }
        for kind in [0x24, 0x25] {
            g.write_u8(COLOSSEUM + kind, 0);
        }
        if s.tables.is_none() {
            s.tables = Some(Arc::new(arena_catalog::tables(g)));
            s.loaded = arena_maker::loaded(g);
        }
        let players = crate::coop::real_players(g);
        teams(g, &players, &s.team);
        // The controllers' own scripts go for "the player" by name too.
        for &(w, t) in s.made.iter().filter(|_| s.phase == Phase::Fight) {
            let ctrl = g.read_u32(w + CTRL);
            if ctrl == 0 || !arena_maker::there(g, w) || g.read_u32(ctrl + CTRL_OWNER) != w {
                continue;
            }
            let to = g.read_u32(ctrl + CTRL_TARGET);
            if players.contains(&to) && to != 0 && g.read_u8(to + GROUP) == t {
                let foe = nearest_foe(g, w, &players, &s.made);
                g.write_u32(ctrl + CTRL_TARGET, foe);
                g.write_u32(w + crate::coop::TARGET, foe);
                if std::env::var_os("SOR_TEAMS_TRACE").is_some() {
                    s.log.push(format!("TEAMSX {w:x} off its own player {to:x}, now {foe:x}"));
                }
            }
        }
        step(g, &mut s, &players);
        let mut st = lock(&self.st);
        let mut log = std::mem::take(&mut st.log);
        log.append(&mut s.log);
        s.log = log;
        *st = s;
    }
}

/// What the computer fighters wear (helmet, shoulder guards), and more of
/// the same kinds: armour ids 50 to 55.
pub const WORN: std::ops::RangeInclusive<u16> = 50..=55;

/// The colour of `owner`'s team, if that is a computer fighter.
pub(crate) fn team_colour(g: &mut dyn Guest, players: &[u32; 4], owner: u32) -> Option<[f32; 3]> {
    let em = !players.contains(&owner) && (0x10_0000..0x200_0000 - 0x1000).contains(&owner) && owner & 3 == 0;
    if !em || g.read_u8(owner + 1) != 2 && g.read_u8(owner + 1) != 1 {
        return None;
    }
    TEAM_RGB.get(g.read_u8(owner + GROUP) as usize).copied()
}

/// The nearest fighter `em` is out for, player or computer.
fn nearest_foe(g: &mut dyn Guest, em: u32, players: &[u32; 4], made: &[(u32, u8)]) -> u32 {
    let mask = g.read_u8(em + LOCK_MASK);
    let at = |g: &mut dyn Guest, w: u32| [0, 8].map(|o| g.read_f32(w + POS + o).to_f64());
    let me = at(g, em);
    let mut best = (f64::MAX, 0);
    for w in players.iter().copied().chain(made.iter().map(|m| m.0)) {
        if w == 0 || w == em || mask >> (g.read_u8(w + GROUP) & 7) & 1 == 0 || g.read_i16(w + LIFE) < 0 || !arena_maker::there(g, w) {
            continue;
        }
        let p = at(g, w);
        let d = (p[0] - me[0]).powi(2) + (p[1] - me[1]).powi(2);
        if d < best.0 {
            best = (d, w);
        }
    }
    best.1
}

/// Every player in their team: whose they are, whom they may hit and lock
/// on to (the rest of the masks as the game has them).
fn teams(g: &mut dyn Guest, players: &[u32; 4], team: &[u8; 4]) {
    for (k, &w) in players.iter().enumerate().filter(|(_, &w)| w != 0) {
        g.write_u8(w + GROUP, team[k]);
        for m in [HIT_MASK, LOCK_MASK] {
            let v = g.read_u8(w + m);
            g.write_u8(w + m, v & !3 | 1 << (1 - team[k]));
        }
    }
}

fn step(g: &mut dyn Guest, s: &mut TeamState, players: &[u32; 4]) {
    s.clock += 1;
    let away = crate::coop::AWAY.load(std::sync::atomic::Ordering::Relaxed);
    match s.phase {
        Phase::Opening => {
            // (While the game's line-up runs, until Cross or its own end,
            // everyone stands frozen.)
            if s.clock >= OPENING && g.read_u32(COLOSSEUM + LINE_UP) == 0 {
                clear(g, s, players);
            }
        }
        Phase::Clear => {
            if s.clock >= CLEAR {
                round(g, s, players);
            }
        }
        Phase::Fight => {
            let mut life = [0i64; 2];
            let mut up = [0u8; 2];
            let mut playing = false;
            for (k, &w) in players.iter().enumerate().filter(|(_, &w)| w != 0) {
                let l = g.read_i16(w + LIFE);
                if away & 1 << k == 0 && l >= 0 && !crate::coop::is_down(g, w) {
                    up[s.team[k] as usize] += 1;
                    life[s.team[k] as usize] += l as i64;
                    playing = true;
                }
            }
            s.made.retain(|&(w, t)| {
                let (mut max, mut l) = (g.read_i16(w + LIFE_MAX), g.read_i16(w + LIFE));
                // (The game sets a new fighter's life on its first frames.)
                if max > 0 && max != FIGHTER_LIFE && l > 0 {
                    (max, l) = (FIGHTER_LIFE, FIGHTER_LIFE);
                    g.write_u16(w + LIFE_MAX, max as u16);
                    g.write_u16(w + LIFE, l as u16);
                }
                let on = arena_maker::there(g, w) && (max <= 0 || l > 0);
                if on {
                    up[t as usize] += 1;
                    life[t as usize] += l.max(0) as i64;
                }
                on
            });
            s.standing = up;
            s.left = s.left.saturating_sub(1);
            if !playing {
                s.left = s.left.min(NO_PLAYERS_TICKS);
            }
            if let Some((t, n)) = s.test_slay.filter(|x| x.1 > 0 && s.clock % x.1 == 0) {
                let _ = n;
                if let Some(m) = s.made.iter().find(|m| m.1 == t) {
                    g.call(arena_maker::KILL_REQ, &[m.0 as u64], &[]);
                }
            }
            let Some(won) = decide(up, life, s.left == 0) else { return };
            if let Some(t) = won {
                s.score[t as usize] += 1;
                if s.score[t as usize] >= ROUNDS_TO_WIN {
                    s.match_winner = Some(t);
                    s.matches[t as usize] += 1;
                }
            }
            s.result = Some(won);
            (s.phase, s.clock) = (Phase::Over, 0);
            s.log.push(format!("TEAMS round {} to {} after {} s, up {up:?} score {:?} match {:?}", s.round, won.map_or("nobody", |t| TEAM_NAMES[t as usize]), (ROUND_TICKS - s.left) / TICKS, s.score, s.match_winner));
        }
        Phase::Over => {
            if s.clock >= if s.match_winner.is_some() { MATCH_GAP } else { ROUND_GAP } {
                if s.match_winner.take().is_some() {
                    s.score = [0; 2];
                    s.round = 0;
                }
                clear(g, s, players);
            }
        }
    }
}

/// Everything of the last round goes: fighters, bodies, weapons nobody of
/// the players holds.
fn clear(g: &mut dyn Guest, s: &mut TeamState, players: &[u32; 4]) {
    for head in [enemies::EM_LIST, enemies::NPC_LIST] {
        for w in arena_maker::works(g, head) {
            arena_maker::go_away(g, w);
        }
    }
    arena_maker::clear_weapons(g, players);
    s.made.clear();
    (s.phase, s.clock) = (Phase::Clear, 0);
}

fn round(g: &mut dyn Guest, s: &mut TeamState, players: &[u32; 4]) {
    let Some(field) = FIELDS.iter().find(|f| f.area == s.place().area) else { return };
    let Some(t) = s.tables.clone() else { return };
    let inside: [bool; 4] = players.map(|w| w != 0);
    let fill = s.fill(&inside);
    let mut missing = 0;
    for team in [RED, BLUE] {
        let here: Vec<u32> = (0..4).filter(|&k| inside[k] && s.team[k] == team).map(|k| players[k]).collect();
        let n = here.len() + fill[team as usize];
        // The players in the middle of their line, the others around them.
        let first = fill[team as usize] / 2;
        for (j, &w) in here.iter().enumerate() {
            let sp = field.spot(team, first + j, n, 0.0);
            let max = g.read_i16(w + LIFE_MAX);
            crate::coop::stand_up(g, w, max.max(1));
            set_down(g, w, sp.at);
            g.write_u16(w + TURN, sp.turn as u16);
        }
        for i in 0..fill[team as usize] {
            let at = if i < first { i } else { i + here.len() };
            let x = fighter(&s.loaded, team, i, field.spot(team, at, n, 0.0));
            match arena_maker::make_fighter(g, &t, &s.loaded, &x, s.place().fights, false) {
                0 => missing += 1,
                w => s.made.push((w, team)),
            }
        }
        for (i, id) in RACK.into_iter().filter(|w| s.loaded.weapons.contains(w)).take(RACK_SIZE).enumerate() {
            let item = Item { what: What::Weapon(id), spot: field.spot(team, i, RACK_SIZE, 90.0), refill: false };
            missing += (arena_maker::make_item(g, &t, &s.loaded, &item) == 0) as u32;
        }
    }
    s.round += 1;
    s.result = None;
    s.left = ROUND_TICKS;
    (s.phase, s.clock) = (Phase::Fight, 0);
    s.log.push(format!("TEAMS round {} begins: {} computer fighters ({fill:?}), {missing} missing", s.round, s.made.len()));
}

/// A player to another place in one step. The game sweeps its walls from
/// where it last tested the player's spheres (a work at +0x3cc: 4 spheres,
/// each with this position and the one before), so those go along: else a
/// wall between the two places catches them.
fn set_down(g: &mut dyn Guest, w: u32, at: [f32; 3]) {
    const SPHERES: u32 = 0x3cc;
    let at = at.map(Ps2F32::from_f32_bits);
    let work = g.read_u32(w + SPHERES);
    if work != 0 {
        for sphere in 0..4 {
            for (i, v) in at.iter().enumerate() {
                for tested in [0x20, 0x30] {
                    g.write_f32(work + 0x50 * sphere + tested + 4 * i as u32, *v);
                }
            }
        }
    }
    crate::coop::put(g, w, at);
}

impl CallHook for TeamHooks {
    fn name(&self) -> &str {
        "team fights"
    }

    fn addrs(&self) -> Vec<u32> {
        use crate::coop_modes::{ALL_DIE_CHECK, ALL_KILL_CHECK, SCENE_DIE_CNT_GET};
        vec![CHARACTER_SET, UNIT_SET, WEP_SET_BY_FILE, ROUND_GOAL, PLAYER_MOVE, AREA_INIT, TARGET_RECALC, ALL_DIE_CHECK, ALL_KILL_CHECK, SCENE_DIE_CNT_GET]
    }

    fn before(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
        if !lock(&self.st).on {
            return;
        }
        let g = cx.guest();
        match call.addr {
            AREA_INIT => lock(&self.st).begin(),
            PLAYER_MOVE => self.frame(g),
            // The place's own fighters, weapons and goal are never made
            // (this module's own calls are not hooked).
            CHARACTER_SET | UNIT_SET | WEP_SET_BY_FILE | ROUND_GOAL if self.here(g) => call.ret = Some((0, Ps2F32::ZERO)),
            _ => {}
        }
    }

    fn after(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
        if call.addr == TARGET_RECALC {
            if lock(&self.st).on && self.here(cx.guest()) {
                self.retarget(cx.guest(), call.int.first().copied().unwrap_or(0) as u32);
            }
            return;
        }
        use crate::coop_modes::{ALL_DIE_CHECK, ALL_KILL_CHECK, SCENE_DIE_CNT_GET};
        if !matches!(call.addr, ALL_DIE_CHECK | ALL_KILL_CHECK | SCENE_DIE_CNT_GET) || !lock(&self.st).on || !self.here(cx.guest()) {
            return;
        }
        // The arena's own script never sees its fight won.
        call.ret = Some(match call.addr {
            SCENE_DIE_CNT_GET => ((call.ret.map_or(0, |r| r.0) as i32 - 1) as i64 as u64, Ps2F32::ZERO),
            _ => (0, Ps2F32::ZERO),
        });
    }

    fn net_save(&self, w: &mut sor_platform::Writer) -> bool {
        let s = lock(&self.st);
        w.bool(s.on);
        let result = s.result.map_or(0, |r| r.map_or(1, |t| 2 + t));
        for v in [s.place, s.size, s.phase as u8, s.score[0], s.score[1], result, s.match_winner.map_or(0xff, |t| t), s.standing[0], s.standing[1]] {
            w.u8(v);
        }
        s.team.iter().for_each(|&t| w.u8(t));
        for v in [s.round, s.matches[0], s.matches[1], s.clock, s.left] {
            w.u32(v);
        }
        w.len(s.made.len());
        for &(a, t) in &s.made {
            w.u32(a);
            w.u8(t);
        }
        true
    }

    fn net_load(&mut self, r: &mut sor_platform::Reader<'_>) -> Result<(), sor_platform::SnapError> {
        let on = r.bool()?;
        let mut b = [0u8; 9];
        for v in &mut b {
            *v = r.u8()?;
        }
        let mut team = [0u8; 4];
        for v in &mut team {
            *v = r.u8()? & 1;
        }
        let mut n = [0u32; 5];
        for v in &mut n {
            *v = r.u32()?;
        }
        let mut made = Vec::new();
        for _ in 0..r.len(256)? {
            made.push((r.u32()?, r.u8()? & 1));
        }
        let mut s = lock(&self.st);
        let log = std::mem::take(&mut s.log);
        // (The place's tables are read again from the game's memory: the
        // same on every PC.)
        *s = TeamState {
            on,
            place: b[0] % PLACES.len() as u8,
            size: b[1],
            team,
            phase: [Phase::Opening, Phase::Clear, Phase::Fight, Phase::Over][b[2] as usize & 3],
            round: n[0],
            score: [b[3], b[4]],
            matches: [n[1], n[2]],
            result: match b[5] {
                0 => None,
                1 => Some(None),
                t => Some(Some(t & 1)),
            },
            match_winner: Some(b[6]).filter(|&t| t < 2),
            clock: n[3],
            left: n[4],
            standing: [b[7], b[8]],
            made,
            tables: None,
            loaded: Loaded::default(),
            test_slay: s.test_slay,
            log,
        };
        Ok(())
    }

    fn rewind_save(&self) -> Option<Box<dyn std::any::Any + Send>> {
        let mut s = lock(&self.st).clone();
        s.log = Vec::new();
        Some(Box::new(s))
    }

    fn rewind_load(&mut self, state: &(dyn std::any::Any + Send)) {
        if let Some(s) = state.downcast_ref::<TeamState>() {
            let mut st = lock(&self.st);
            let log = std::mem::take(&mut st.log);
            *st = TeamState { log, ..s.clone() };
        }
    }
}

/// Installs the hooks (off: does nothing).
pub fn install(m: &mut crate::Machine) -> TeamHandle {
    let st: TeamHandle = Arc::default();
    m.hooks.get_or_insert_with(|| Box::new(crate::hooks::Hooks::new())).add(Box::new(TeamHooks { st: st.clone() }));
    st
}

/// Test programs: SOR_TEAMS=PLACE:SIZE:TEAMS ("0:4:0101" = place 0, four a
/// side, players 1 and 3 red, 2 and 4 blue); the program warps to the
/// place. "off" = the hooks installed, but off. SOR_TEAMS_SLAY=T:N: one
/// computer fighter of team T falls every N ticks.
pub fn from_env(m: &mut crate::Machine) -> Option<TeamHandle> {
    let v = std::env::var("SOR_TEAMS").ok()?;
    let h = install(m);
    let p: Vec<&str> = v.split(':').collect();
    if let [place, size, teams] = p[..] {
        let mut team = [0; 4];
        for (t, c) in team.iter_mut().zip(teams.bytes()) {
            *t = c & 1;
        }
        let mut s = lock(&h);
        s.test_slay = std::env::var("SOR_TEAMS_SLAY").ok().and_then(|v| v.split_once(':').and_then(|(t, n)| Some((t.parse().ok()?, n.parse().ok()?))));
        s.start(place.parse().unwrap_or(0), size.parse().unwrap_or(DEFAULT_SIZE), team);
    }
    Some(h)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sides_are_even() {
        let mut s = TeamState::default();
        s.start(0, 4, [0, 1, 0, 0]);
        assert_eq!(s.fill(&[true, false, false, false]), [3, 4]);
        assert_eq!(s.fill(&[true, true, true, false]), [2, 3]);
        // More players on one side than asked for: the other side grows.
        s.start(0, 1, [0; 4]);
        assert_eq!(s.fill(&[true; 4]), [0, 4]);
    }

    /// The state survives a hand-over to a friend's PC.
    #[test]
    fn net_state_round_trips() {
        let a = TeamHooks { st: Arc::default() };
        {
            let mut s = lock(&a.st);
            s.start(3, 5, [0, 1, 1, 0]);
            (s.phase, s.round, s.score, s.result, s.clock, s.left) = (Phase::Over, 4, [2, 3], Some(Some(BLUE)), 77, 1234);
            (s.match_winner, s.matches, s.standing) = (Some(BLUE), [1, 2], [0, 3]);
            s.made = vec![(0x1d0_0000, RED), (0x1d1_0000, BLUE)];
        }
        let mut w = sor_platform::Writer::new();
        assert!(a.net_save(&mut w));
        let bytes = w.buf;
        let mut b = TeamHooks { st: Arc::default() };
        b.net_load(&mut sor_platform::Reader::new(&bytes)).expect("loads");
        assert_eq!(format!("{:?}", lock(&a.st)), format!("{:?}", lock(&b.st)));
    }

    #[test]
    fn rounds_are_decided() {
        assert_eq!(decide([2, 1], [10, 900], false), None);
        assert_eq!(decide([2, 1], [10, 900], true), Some(Some(RED)));
        assert_eq!(decide([1, 1], [10, 900], true), Some(Some(BLUE)));
        assert_eq!(decide([1, 1], [9, 9], true), Some(None));
        assert_eq!(decide([0, 3], [0, 9], false), Some(Some(BLUE)));
        assert_eq!(decide([0, 0], [0, 0], false), Some(None));
    }

    /// Every place has a field, and both lines (and the weapons behind
    /// them) stand on its clear ground, with room between neighbours.
    #[test]
    fn lines_fit_the_fields() {
        for p in &PLACES {
            let f = FIELDS.iter().find(|f| f.area == p.area).expect("a field for every place");
            let n = MAX_SIZE as usize;
            let far = |s: Spot| (s.at[0] - f.at[0]).hypot(s.at[2] - f.at[2]);
            for team in [RED, BLUE] {
                assert!((0..n).all(|i| far(f.spot(team, i, n, 0.0)) < f.r), "{}", p.name);
                assert!((0..RACK_SIZE).all(|i| far(f.spot(team, i, RACK_SIZE, 90.0)) < f.r), "{}", p.name);
            }
            assert!((f.spot(RED, 1, n, 0.0).at[2] - f.spot(RED, 0, n, 0.0).at[2]) >= 70.0);
        }
    }
}
