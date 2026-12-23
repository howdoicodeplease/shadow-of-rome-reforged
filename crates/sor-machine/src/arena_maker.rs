//! Arena Maker, the game's side: builds the fight of an arena file
//! ([`crate::arena_file`]) in one of the game's own arenas.
//!
//! While an arena is set, its place starts empty: the area's own fighters
//! and the weapons lying about are never made (`character_set` and
//! `wep_set_by_file` answered with nothing, as Fight Each Other does), and
//! the arena script never hears that the fight is over. The file's items
//! and waves are then made with the same calls the game's own placement
//! files go through, so every fighter is a real one with its own AI,
//! weapons and life. Only things whose model is loaded in the place are
//! made ([`Loaded`]); a file asking for anything else is still played,
//! with the nearest thing the place has, or without it.
//!
//! In the editor ([`MakerState::editing`]) the wave being edited stands
//! still instead of fighting, and is made again whenever the host changes
//! the arena.
//!
//! No arena set (the default): nothing is touched.

use std::sync::{Arc, Mutex};

use crate::arena_catalog::{self, Entry, Tables, FIGHTER_INFO};
use crate::arena_file::{Arena, Fighter, Item, Side, Spot, What, When, Win};
use crate::enemies::{self, CHARACTER_SET};
use crate::hooks::{Call, CallHook, HookCx};
use sor_ps2::Ps2F32;
use sor_sim::guest::Guest;

/// The game ticks this often.
pub const TICKS: u32 = 60;
/// From walking in to the first wave.
const OPENING: u32 = 90;
/// Between a beaten wave and the next.
const GAP: u32 = 2 * TICKS;
/// Further than this from their spot, someone has moved (the walls push
/// a little as they are put down).
const STIR: f32 = 60.0;
/// Online, from a won arena to the next go at it.
const AGAIN: u32 = 8 * TICKS;
/// No wave walks in on top of this many standing fighters (the game's
/// work pool and frame time).
pub const MAX_STANDING: usize = 16;

const PLAYER_MOVE: u32 = 0x0016_e870;
const AREA_INIT: u32 = 0x001e_7250;
const WEP_SET_BY_FILE: u32 = 0x0030_86c0;
/// `classENEMY_MAN::unit_set`: the other way areas place fighters.
const UNIT_SET: u32 = 0x001d_6110;
/// `Colosseum_Ext_Cockpit`: the round's own goal on screen (points to
/// reach, statues left, a timer).
const ROUND_GOAL: u32 = 0x001f_e3c0;
const WEAPON_SET: u32 = 0x0030_8630;
const WORK_MALLOC: u32 = 0x0016_f040;
pub(crate) const KILL_REQ: u32 = 0x0024_8e50;
/// `classENEMY_MAN` (`character_set`'s `this`).
const ENEMY_MAN: u32 = 0x004e_7ce0;
/// `classMDR_MAN`: list of loaded models (next +0, group +8, id +9).
const MDR_MAN: u32 = 0x004b_1bf8;
/// `Global.Area_no`.
const AREA_NO: u32 = 0x004b_e2e8;
/// classAREA: +0x65 warp request, +0x66 door, +0x67 scene, +0x68 area.
const AREA: u32 = 0x004e_a0d0;
/// The game's running save block, and the copy Continue after Game Over
/// reloads (`Load_ContinueData`).
const SAVE_NOW: u32 = 0x0055_1c00;
const SAVE_CONTINUE: u32 = 0x0055_2f60;
const SAVE_LEN: u32 = 0x1360;

/// `classCOLOSSEUM`: +0x1c the round's win rule (`mpProg_adr`), +0x28 its
/// set piece (`mpBattle_ctrl_prog_adr`); the game skips either when 0.
pub(crate) const COLOSSEUM: u32 = 0x0055_f830;

const GROUP_FIGHTER: u8 = 2;
const GROUP_WEAPON: u8 = 4;
const GROUP_OBJECT: u8 = 8;
/// The box objects that hold a weapon or food (their first setting).
pub const CRATES: [u8; 2] = [0x0e, 0x18];

const POS: u32 = 0x90;
/// A weapon's position.
const WEP_POS: u32 = 0x3c0;
/// The character holding (or wearing) a weapon.
const WEP_OWNER: u32 = 0x384;
const LIFE_MAX: u32 = 0x380;
const LIFE: u32 = 0x382;
const SET_POS: u32 = 0x390;

/// Models loaded in the place: what can be made there.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Loaded {
    pub fighters: Vec<u8>,
    pub weapons: Vec<u8>,
    pub objects: Vec<u8>,
}

pub fn loaded(g: &mut dyn Guest) -> Loaded {
    let mut l = Loaded::default();
    let mut p = g.read_u32(MDR_MAN);
    for _ in 0..1024 {
        if p == 0 {
            break;
        }
        let id = g.read_u8(p + 9);
        match g.read_u8(p + 8) {
            GROUP_FIGHTER => l.fighters.push(id),
            GROUP_WEAPON => l.weapons.push(id),
            GROUP_OBJECT => l.objects.push(id),
            _ => {}
        }
        p = g.read_u32(p);
    }
    for v in [&mut l.fighters, &mut l.weapons, &mut l.objects] {
        v.sort_unstable();
        v.dedup();
    }
    l
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Phase {
    /// Nothing made yet (walking in).
    #[default]
    Opening,
    Fight,
    Won,
}

/// A fighter this module made.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Made {
    work: u32,
    side: Side,
    champion: bool,
    /// Life in percent, not yet given (the game sets a fighter's life on
    /// its first frames).
    life: Option<u16>,
}

#[derive(Debug, Clone, Default)]
pub struct MakerState {
    /// The arena being played or edited.
    pub arena: Option<Arc<Arena>>,
    /// Changed whenever `arena` does.
    pub version: u32,
    /// The editor is open: this wave stands about, nobody fights.
    pub editing: Option<usize>,
    pub phase: Phase,
    /// Waves walked in so far (counts on when a survival run starts the
    /// waves over).
    pub wave: u32,
    /// Ticks since the fight began, and since the last wave walked in.
    pub clock: u32,
    since: u32,
    /// Ticks since the field was found empty.
    quiet: u32,
    /// Foes standing.
    pub foes: u32,
    /// Champions still to beat (standing or yet to come).
    pub champions: u32,
    /// Foes that have fallen in the fight (not those the win itself fells).
    pub beaten: u32,
    /// Things the file asks for that this place could not make.
    pub missing: u32,
    /// What the place can make, once it is loaded.
    pub tables: Option<Arc<Tables>>,
    pub loaded: Loaded,
    made: Vec<Made>,
    /// Works made for the items, by item.
    items: Vec<u32>,
    /// `version` and wave the editor's standing figures show.
    staged: Option<(u32, usize)>,
    /// Online: a won arena starts over by itself (nobody's own buttons may
    /// decide it: every PC runs the same game).
    pub again: bool,
    /// Tests: one foe falls every so many ticks.
    pub test_slay: u32,
    /// Tests (SOR_ARENA_FALL): every player falls at this tick of the fight.
    pub test_fall: u32,
    pub log: Vec<String>,
}

impl MakerState {
    /// Plays `a` (or edits it: `editing` = the wave to show).
    pub fn set(&mut self, a: Arena, editing: Option<usize>) {
        self.arena = Some(Arc::new(a));
        self.editing = editing;
        self.version = self.version.wrapping_add(1);
    }

    pub fn stop(&mut self) {
        *self = MakerState { version: self.version, test_fall: self.test_fall, ..Default::default() };
    }

    /// A new visit to the place: the fight starts over.
    fn begin(&mut self) {
        *self = MakerState {
            arena: self.arena.take(),
            version: self.version,
            editing: self.editing,
            again: self.again,
            test_slay: self.test_slay,
            test_fall: self.test_fall,
            log: std::mem::take(&mut self.log),
            ..Default::default()
        };
    }

    /// The editor's figures stand in the place (it can be shown).
    pub fn staged(&self) -> bool {
        self.staged.is_some() && self.tables.is_some()
    }

    /// Forgets the figures: the place is about to start over.
    pub fn unstage(&mut self) {
        self.staged = None;
    }

    /// The works of the foes made and not yet seen fallen (test programs).
    pub fn foe_works(&self) -> Vec<u32> {
        self.made.iter().filter(|m| m.side != Side::Ally).map(|m| m.work).collect()
    }

    /// Seconds left to survive.
    pub fn time_left(&self) -> Option<u32> {
        match self.arena.as_ref()?.win {
            Win::Survive(s) => Some((s as u32).saturating_sub(self.clock / TICKS)),
            _ => None,
        }
    }
}

pub type MakerHandle = Arc<Mutex<MakerState>>;

pub fn lock(h: &MakerHandle) -> std::sync::MutexGuard<'_, MakerState> {
    h.lock().unwrap_or_else(|e| e.into_inner())
}

fn f(v: f32) -> Ps2F32 {
    Ps2F32::from_f32_bits(v)
}

/// A work that is still what it was made as (not freed, not going away).
pub(crate) fn there(g: &mut dyn Guest, w: u32) -> bool {
    g.read_u8(w) != 0 && g.read_u8(w) & 8 == 0
}

pub(crate) fn go_away(g: &mut dyn Guest, w: u32) {
    if there(g, w) {
        // `classWORK_MAN::free`: the game's own clean-up frees it.
        g.write_u8(w, 8);
    }
}

/// Every work on a `classWORK_MAN` list (`head`: the list's head).
pub(crate) fn works(g: &mut dyn Guest, head: u32) -> Vec<u32> {
    let mut out = Vec::new();
    let mut p = g.read_u32(head);
    for _ in 0..512 {
        if p == 0 {
            break;
        }
        let w = g.read_u32(p + 4);
        if w != 0 {
            out.push(w);
        }
        p = g.read_u32(p);
    }
    out
}

/// Every weapon work that is not a player's goes away.
pub(crate) fn clear_weapons(g: &mut dyn Guest, players: &[u32; 4]) {
    for w in works(g, enemies::WORK_MAN + 0x10) {
        if !players.contains(&g.read_u32(w + WEP_OWNER)) {
            go_away(g, w);
        }
    }
}

/// The placement entry a fighter is built on: its opening pose and flags.
/// The same body and look with the same style if the place has one, else
/// the nearest to it.
fn template<'a>(t: &'a Tables, x: &Fighter) -> Option<&'a Entry> {
    t.fighters.iter().filter(|e| e.bytes[1] == GROUP_FIGHTER).max_by_key(|e| {
        let b = &e.bytes;
        let foe = b[4] & 1 != 0 && b[4] != 0;
        (b[2] == x.body, b[2] == x.body && b[3] == x.look, foe, std::cmp::Reverse(b[0]))
    })
}

/// `ENEMY_SET_INFO` for a file's fighter. `None`: the place has no
/// fighters at all.
fn info(t: &Tables, l: &Loaded, x: &Fighter, fights: u8, still: bool) -> Option<Vec<u8>> {
    let e = template(t, x)?;
    let mut b = e.bytes.clone();
    if l.fighters.contains(&x.body) {
        // A body the place has loaded but never uses with that look keeps
        // the look it does have.
        if b[2] != x.body {
            (b[2], b[3]) = (x.body, x.look & 3);
        } else if t.fighters.iter().any(|e| e.bytes[2] == x.body && e.bytes[3] == x.look) {
            b[3] = x.look;
        }
    }
    let (team, target, hit) = match x.side {
        Side::Enemy => (1, 1, 1),
        Side::Ally => (0, 2, 2),
        Side::Wild => (1, 3, 3),
    };
    b[4] = target;
    b[5] = fights;
    b[0xc] = team;
    b[0xd] = hit;
    if still {
        (b[4], b[5], b[0xc], b[0xd]) = (0, 0, 4, 0);
    }
    b[0xb] = 0;
    b[0xf] = 0;
    let has = |id: Option<u8>| id.filter(|i| l.weapons.contains(i));
    // Count byte, list and what goes in it: right hand, left hand, head,
    // right shoulder, left shoulder, body.
    let slots = [(6, 0x20, x.right), (7, 0x30, x.left), (8, 0x40, x.armour[0]), (9, 0x50, x.armour[1]), (0xe, 0x60, x.armour[2]), (0xa, 0x70, x.armour[3])];
    for (n, at, id) in slots {
        let id = has(id);
        b[n] = id.is_some() as u8;
        for k in 0..4 {
            let v: u32 = if k == 0 { id.map_or(0x00ff_0000, |i| (i as u32) << 16) } else { 0x00ff_0000 };
            b[at + 4 * k..at + 4 * k + 4].copy_from_slice(&v.to_le_bytes());
        }
    }
    Some(b)
}

/// Runs `f` with `bytes` written over the guest's `at`, then puts back
/// what was there (the game's own tables stay as loaded).
fn borrowed<R>(g: &mut dyn Guest, at: u32, bytes: &[u8], f: impl FnOnce(&mut dyn Guest) -> R) -> R {
    let old: Vec<u8> = (0..bytes.len() as u32).map(|i| g.read_u8(at + i)).collect();
    for (i, b) in bytes.iter().enumerate() {
        g.write_u8(at + i as u32, *b);
    }
    let r = f(g);
    for (i, b) in old.iter().enumerate() {
        g.write_u8(at + i as u32, *b);
    }
    r
}

/// The position vector the game's calls copy, as bytes.
fn vec4(s: &Spot) -> Vec<u8> {
    [s.at[0], s.at[1], s.at[2], 1.0].iter().flat_map(|v| v.to_bits().to_le_bytes()).collect()
}

pub(crate) fn make_fighter(g: &mut dyn Guest, t: &Tables, l: &Loaded, x: &Fighter, fights: u8, still: bool) -> u32 {
    let Some(mut b) = info(t, l, x, fights, still) else { return 0 };
    debug_assert_eq!(b.len(), FIGHTER_INFO as usize);
    // The item list is empty (count 0): the position rides in its room.
    b[0x80..0x90].copy_from_slice(&vec4(&x.spot));
    let at = t.fighters[0].at;
    borrowed(g, at, &b, |g| {
        g.call(CHARACTER_SET, &[ENEMY_MAN as u64, 0, at as u64, (at + 0x80) as u64, x.spot.turn as i64 as u64, -1i64 as u64, 0], &[]).0 as u32
    })
}

pub(crate) fn make_item(g: &mut dyn Guest, t: &Tables, l: &Loaded, x: &Item) -> u32 {
    let scratch = t.fighters.first().or(t.objects.first()).map_or(0, |e| e.at);
    if scratch == 0 {
        return 0;
    }
    let dir = x.spot.turn as i64 as u64;
    let object = |g: &mut dyn Guest, b: [u8; 7], attr: bool| {
        let w = g.call(WORK_MALLOC, &[enemies::WORK_MAN as u64, GROUP_OBJECT as u64, b[0] as u64, b[1] as u64, b[2] as u64], &[]).0 as u32;
        if w == 0 {
            return 0;
        }
        // As `om_set_by_file` sets up the works it makes.
        g.write_u8(w + 5, 0);
        for k in 0..4 {
            g.write_u8(w + 0x18 + k, b[3 + k as usize]);
        }
        g.write_u8(w + 0x696, 0xff);
        g.write_u8(w + 0x697, 0);
        for (k, v) in x.spot.at.iter().chain(&[1.0]).enumerate() {
            g.write_f32(w + SET_POS + 4 * k as u32, f(*v));
        }
        g.write_u16(w + 0x3a0, 0);
        g.write_u16(w + 0x3a2, x.spot.turn as u16);
        g.write_u16(w + 0x3a4, 0);
        if attr {
            let a = g.read_u32(w + 0x6b4);
            g.write_u32(w + 0x6b4, a | 0x8_0000);
        }
        w
    };
    match x.what {
        What::Weapon(id) if l.weapons.contains(&id) => {
            borrowed(g, scratch, &vec4(&x.spot), |g| g.call(WEAPON_SET, &[id as u64, 0, 0, scratch as u64, dir, 0], &[]).0 as u32)
        }
        What::Crate(id) if l.weapons.contains(&id) => {
            let Some(e) = t.objects.iter().find(|e| CRATES.contains(&e.bytes[1]) && l.objects.contains(&e.bytes[1])) else { return 0 };
            let b = &e.bytes;
            object(g, [b[1], b[2], b[3], id, b[5], b[6], b[7]], b[0xc] != 0)
        }
        What::Object(b) if l.objects.contains(&b[0]) => {
            let attr = t.objects.iter().any(|e| e.bytes[1..8] == b && e.bytes[0xc] != 0);
            object(g, b, attr)
        }
        _ => 0,
    }
}

struct MakerHooks {
    st: MakerHandle,
}

impl MakerHooks {
    /// The arena, when its place is the area loaded now.
    fn here(&self, g: &mut dyn Guest) -> Option<Arc<Arena>> {
        let a = lock(&self.st).arena.clone()?;
        (g.read_u16(AREA_NO) == a.place).then_some(a)
    }

    fn frame(&mut self, g: &mut dyn Guest) {
        let Some(a) = self.here(g) else { return };
        // The state is worked on outside the lock: the calls below run
        // game code, and other hooks may look at the state.
        let mut s = lock(&self.st).clone();
        s.log.clear();
        s.clock += 1;
        // The round's own rule (a time limit, points to reach, a team to
        // beat) and its set piece would end the fight or walk others in.
        for prog in [0x1c, 0x28] {
            g.write_u32(COLOSSEUM + prog, 0);
        }
        // Rounds marked as a battle royale look for a target in another
        // way (0x174730), which never finds the player for fighters the
        // round did not place itself: they would stand idle.
        for kind in [0x24, 0x25] {
            g.write_u8(COLOSSEUM + kind, 0);
        }
        if s.tables.is_none() {
            s.tables = Some(Arc::new(arena_catalog::tables(g)));
            s.loaded = loaded(g);
        }
        let t = s.tables.clone().expect("tables");
        match s.editing {
            Some(wave) => stage(g, &mut s, &a, &t, wave),
            None => play(g, &mut s, &a, &t),
        }
        let mut st = lock(&self.st);
        // The host may have changed the arena meanwhile (it runs between
        // frames, so not today; its word is the later one).
        if st.version == s.version {
            let mut log = std::mem::take(&mut st.log);
            log.append(&mut s.log);
            s.log = log;
            *st = s;
        }
    }
}

/// Editor: the items and the wave being edited, standing still.
fn stage(g: &mut dyn Guest, s: &mut MakerState, a: &Arena, t: &Tables, wave: usize) {
    if s.clock < 30 || s.staged == Some((s.version, wave)) {
        return;
    }
    for m in s.made.drain(..) {
        go_away(g, m.work);
    }
    for w in s.items.drain(..) {
        if w != 0 {
            go_away(g, w);
        }
    }
    // What the last wave held, dropped or wore.
    let ps = crate::coop::real_players(g);
    clear_weapons(g, &ps);
    s.staged = Some((s.version, wave));
    s.missing = 0;
    for x in &a.items {
        let w = make_item(g, t, &s.loaded, x);
        s.missing += (w == 0) as u32;
        s.items.push(w);
    }
    for x in a.waves.get(wave).map_or(&[][..], |w| &w.fighters) {
        let w = make_fighter(g, t, &s.loaded, x, 0, true);
        s.missing += (w == 0) as u32;
        if w != 0 {
            s.made.push(Made { work: w, side: Side::Ally, champion: false, life: None });
        }
    }
    s.log.push(format!("MAKER stage wave {wave}: {} figures, {} items, {} missing", s.made.len(), s.items.len(), s.missing));
}

fn play(g: &mut dyn Guest, s: &mut MakerState, a: &Arena, t: &Tables) {
    if s.phase == Phase::Opening {
        if s.clock == OPENING / 2 {
            if let Some(sp) = &a.start {
                let ps = crate::coop::real_players(g);
                for (k, &pl) in ps.iter().enumerate().filter(|(_, &p)| p != 0) {
                    let at = [sp.at[0] + [0.0, 60.0, -60.0, 0.0][k], sp.at[1], sp.at[2] + [0.0, 0.0, 0.0, 60.0][k]];
                    crate::coop::put(g, pl, at.map(f));
                    g.write_u16(pl + 0xb2, sp.turn as u16);
                }
            }
            for x in &a.items {
                let w = make_item(g, t, &s.loaded, x);
                s.missing += (w == 0) as u32;
                s.items.push(w);
            }
        }
        if s.clock < OPENING {
            return;
        }
        s.phase = Phase::Fight;
        s.clock = 0;
        s.champions = a.waves.iter().flat_map(|w| &w.fighters).filter(|x| x.champion && x.side != Side::Ally).count() as u32;
        next_wave(g, s, a, t);
        return;
    }
    // The place's opening line-up (most wait for Cross) holds everyone
    // where they were put: the fight's clock starts with the first step.
    if s.phase == Phase::Fight && s.clock == 1 && s.wave == 1 && !stirred(g, s, a) {
        (s.clock, s.since) = (0, 0);
    }
    // Who is still standing.
    let mut left = Vec::with_capacity(s.made.len());
    s.foes = 0;
    for mut m in std::mem::take(&mut s.made) {
        let max = g.read_i16(m.work + LIFE_MAX);
        if let (Some(p), true) = (m.life, max > 0) {
            let v = (max as i32 * p as i32 / 100).clamp(1, i16::MAX as i32) as u16;
            g.write_u16(m.work + LIFE_MAX, v);
            g.write_u16(m.work + LIFE, v);
            m.life = None;
        }
        if there(g, m.work) && (max <= 0 || g.read_i16(m.work + LIFE) > 0) {
            s.foes += (m.side != Side::Ally) as u32;
            left.push(m);
        } else {
            if m.champion {
                s.champions = s.champions.saturating_sub(1);
            }
            if s.phase == Phase::Fight {
                s.beaten += (m.side != Side::Ally) as u32;
            }
        }
    }
    s.made = left;
    if s.phase == Phase::Won {
        s.since += 1;
        if s.again && s.since == AGAIN {
            ask_for(g, a.place, a.scene);
        }
        return;
    }
    s.since += 1;
    if s.test_slay > 0 && s.clock > 0 && s.clock % s.test_slay == 0 {
        if let Some(m) = s.made.iter().find(|m| m.side != Side::Ally) {
            g.call(KILL_REQ, &[m.work as u64], &[]);
        }
    }
    if s.test_fall > 0 && s.clock == s.test_fall {
        for slot in 0..4 {
            let pl = g.read_u32(crate::coop::PLAYER_SLOTS + 4 * slot);
            if pl != 0 {
                crate::coop::fall_down(g, pl);
            }
        }
    }
    let last = s.wave as usize >= a.waves.len();
    let won = match a.win {
        Win::All => last && s.foes == 0,
        Win::Champion => s.champions == 0,
        Win::Survive(sec) => s.clock >= sec as u32 * TICKS,
    };
    if won {
        s.phase = Phase::Won;
        s.since = 0;
        s.log.push(format!("MAKER won after {} waves, {} s", s.wave, s.clock / TICKS));
        // Whoever is left falls (the time is up, or their champion fell).
        for m in s.made.iter().filter(|m| m.side != Side::Ally) {
            g.call(KILL_REQ, &[m.work as u64], &[]);
        }
        return;
    }
    if last && !matches!(a.win, Win::Survive(_)) {
        return;
    }
    s.quiet = if s.foes == 0 { s.quiet + 1 } else { 0 };
    let due = match a.waves[s.wave as usize % a.waves.len()].when {
        When::Clear => s.quiet >= GAP,
        // Beaten early: no use waiting out a long time on an empty field.
        When::After(sec) => s.since >= sec as u32 * TICKS || s.quiet >= GAP * 2,
    };
    if due {
        next_wave(g, s, a, t);
    }
}

/// Someone in the first wave has left the spot they were put on, or has
/// fallen (or nobody is there who could). Not the players: the line-up
/// moves them about.
fn stirred(g: &mut dyn Guest, s: &MakerState, a: &Arena) -> bool {
    let first = &a.waves[0].fighters;
    s.made.len() < first.len() - s.missing.min(first.len() as u32) as usize
        || s.made.is_empty()
        || s.made.iter().any(|m| {
            let [x, z] = [0, 8].map(|o| g.read_f32(m.work + POS + o).to_f64() as f32);
            first.iter().all(|f| (x - f.spot.at[0]).powi(2) + (z - f.spot.at[2]).powi(2) > STIR * STIR)
        })
}

fn side_of(b: u8) -> Side {
    [Side::Enemy, Side::Ally, Side::Wild].into_iter().find(|s| *s as u8 == b).unwrap_or(Side::Enemy)
}

fn next_wave(g: &mut dyn Guest, s: &mut MakerState, a: &Arena, t: &Tables) {
    let n = a.waves[s.wave as usize % a.waves.len()].fighters.len();
    // Full: wait for someone to fall.
    if n > 0 && s.wave > 0 && enemies::alive(g) + n > MAX_STANDING.max(n) {
        return;
    }
    let wave = s.wave as usize % a.waves.len();
    let fights = place(a).map_or(9, |p| p.fights);
    if s.wave > 0 {
        for (k, x) in a.items.iter().enumerate().filter(|(_, x)| x.refill) {
            // Only what is no longer lying where it was put.
            let old = s.items.get(k).copied().unwrap_or(0);
            let pos = if matches!(x.what, What::Weapon(_)) { WEP_POS } else { POS };
            let near = old != 0 && there(g, old) && {
                let d = [0, 2].map(|i| g.read_f32(old + pos + 4 * i).to_f64() as f32 - x.spot.at[i as usize]);
                d[0] * d[0] + d[1] * d[1] < 80.0 * 80.0
            };
            if !near && k < s.items.len() {
                s.items[k] = make_item(g, t, &s.loaded, x);
            }
        }
    }
    let mut made = 0;
    for x in &a.waves[wave].fighters {
        let w = make_fighter(g, t, &s.loaded, x, fights, false);
        if w == 0 {
            s.missing += 1;
            // Nobody to beat: it does not count.
            if x.champion && x.side != Side::Ally {
                s.champions = s.champions.saturating_sub(1);
            }
            continue;
        }
        made += 1;
        s.made.push(Made { work: w, side: x.side, champion: x.champion && x.side != Side::Ally, life: (x.life != 100).then_some(x.life) });
        s.foes += (x.side != Side::Ally) as u32;
    }
    s.wave += 1;
    s.since = 0;
    s.quiet = 0;
    s.log.push(format!("MAKER wave {} at {} s: {made} of {n} fighters", s.wave, s.clock / TICKS));
}

impl CallHook for MakerHooks {
    fn name(&self) -> &str {
        "arena maker"
    }

    fn addrs(&self) -> Vec<u32> {
        use crate::coop_modes::{ALL_DIE_CHECK, ALL_KILL_CHECK, SCENE_DIE_CNT_GET};
        vec![CHARACTER_SET, UNIT_SET, WEP_SET_BY_FILE, ROUND_GOAL, PLAYER_MOVE, AREA_INIT, ALL_DIE_CHECK, ALL_KILL_CHECK, SCENE_DIE_CNT_GET]
    }

    fn before(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
        if lock(&self.st).arena.is_none() {
            return;
        }
        let g = cx.guest();
        match call.addr {
            AREA_INIT => {
                let (now, next) = (g.read_u16(AREA_NO), g.read_u16(AREA + 0x68));
                let mut s = lock(&self.st);
                s.begin();
                s.log.push(format!("MAKER area {now:03x} (asked for {next:03x}) from {:x}", call.caller));
                drop(s);
                if self.here(g).is_some() {
                    continue_here(g);
                }
            }
            PLAYER_MOVE => self.frame(g),
            CHARACTER_SET | UNIT_SET => {
                // Whoever asks: the placement files or the area's own script
                // (this module's calls are not hooked).
                if self.here(g).is_some() {
                    call.ret = Some((0, Ps2F32::ZERO));
                }
            }
            WEP_SET_BY_FILE | ROUND_GOAL => {
                if self.here(g).is_some() {
                    call.ret = Some((0, Ps2F32::ZERO));
                }
            }
            _ => {}
        }
    }

    fn after(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
        use crate::coop_modes::{ALL_DIE_CHECK, ALL_KILL_CHECK, SCENE_DIE_CNT_GET};
        if !matches!(call.addr, ALL_DIE_CHECK | ALL_KILL_CHECK | SCENE_DIE_CNT_GET) || lock(&self.st).arena.is_none() {
            return;
        }
        if self.here(cx.guest()).is_none() {
            return;
        }
        // The arena's own script never sees its fight won: the file says
        // when it is.
        call.ret = Some(match call.addr {
            SCENE_DIE_CNT_GET => ((call.ret.map_or(0, |r| r.0) as i32 - 1) as i64 as u64, Ps2F32::ZERO),
            _ => (0, Ps2F32::ZERO),
        });
    }

    fn net_save(&self, w: &mut sor_platform::Writer) -> bool {
        let s = lock(&self.st);
        // The arena itself too: a player who joins gets the host's.
        let text = s.arena.as_ref().map(|a| a.print()).unwrap_or_default();
        w.len(text.len());
        text.bytes().for_each(|b| w.u8(b));
        w.u32(s.version);
        w.u32(s.editing.map_or(u32::MAX, |e| e as u32));
        w.bool(s.again);
        w.u8(s.phase as u8);
        for v in [s.wave, s.clock, s.since, s.quiet, s.foes, s.champions, s.missing, s.beaten] {
            w.u32(v);
        }
        w.bool(s.tables.is_some());
        w.len(s.made.len());
        for m in &s.made {
            w.u32(m.work);
            w.u8(m.side as u8);
            w.bool(m.champion);
            w.u16(m.life.unwrap_or(0));
        }
        w.len(s.items.len());
        s.items.iter().for_each(|&i| w.u32(i));
        true
    }

    fn net_load(&mut self, r: &mut sor_platform::Reader<'_>) -> Result<(), sor_platform::SnapError> {
        let n = r.len(crate::arena_file::MAX_FILE)?;
        let mut text = Vec::with_capacity(n);
        for _ in 0..n {
            text.push(r.u8()?);
        }
        let arena = Arena::parse(&String::from_utf8_lossy(&text)).ok().map(Arc::new);
        let version = r.u32()?;
        let editing = Some(r.u32()?).filter(|&e| e != u32::MAX).map(|e| e as usize);
        let again = r.bool()?;
        let phase = match r.u8()? {
            1 => Phase::Fight,
            2 => Phase::Won,
            _ => Phase::Opening,
        };
        let mut v = [0u32; 8];
        for x in &mut v {
            *x = r.u32()?;
        }
        let had_tables = r.bool()?;
        let mut made = Vec::new();
        for _ in 0..r.len(4096)? {
            made.push(Made { work: r.u32()?, side: side_of(r.u8()?), champion: r.bool()?, life: Some(r.u16()?).filter(|&l| l != 0) });
        }
        let mut items = Vec::new();
        for _ in 0..r.len(4096)? {
            items.push(r.u32()?);
        }
        let mut s = lock(&self.st);
        // The place's tables are read from game memory again if they are
        // not known here: the same bytes on every machine.
        let (tables, loaded) = (s.tables.take().filter(|_| had_tables), std::mem::take(&mut s.loaded));
        let log = std::mem::take(&mut s.log);
        *s = MakerState {
            arena, version, editing, phase, wave: v[0], clock: v[1], since: v[2], quiet: v[3], foes: v[4], champions: v[5], missing: v[6], beaten: v[7], tables, loaded, made, items, staged: None, again, test_slay: s.test_slay, test_fall: s.test_fall, log,
        };
        Ok(())
    }

    fn rewind_save(&self) -> Option<Box<dyn std::any::Any + Send>> {
        let mut s = lock(&self.st).clone();
        s.log = Vec::new();
        Some(Box::new(s))
    }

    fn rewind_load(&mut self, state: &(dyn std::any::Any + Send)) {
        if let Some(s) = state.downcast_ref::<MakerState>() {
            let mut st = lock(&self.st);
            let log = std::mem::take(&mut st.log);
            *st = MakerState { log, ..s.clone() };
        }
    }
}

/// A place an arena can be made in. All were checked to load by a plain
/// move and to run a made fight from the first wave to the win.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    pub area: u16,
    pub scene: u8,
    pub name: &'static str,
    /// What it is good for, one line.
    pub about: &'static str,
    /// The controller type (`ENEMY_SET_INFO` +5) whose script goes for the
    /// player wherever it is put. The area's others wait for their own
    /// round's steps, or walk off along its story.
    pub(crate) fights: u8,
}

pub const PLACES: [Place; 6] = [
    Place { area: 0x71, scene: 0xff, name: "The Arena", about: "Sand cut up by walls and gates. Giants and gladiators.", fights: 5 },
    Place { area: 0x72, scene: 0xff, name: "The Statue Ground", about: "The open sand, with giants' armour, halberds and statues to smash.", fights: 5 },
    Place { area: 0x73, scene: 0xff, name: "Under the North Wall", about: "Walls, ladders and high ground. Amazon archers and crates.", fights: 9 },
    Place { area: 0x76, scene: 0xff, name: "The Siege Engines", about: "A sunken pit and a catapult. Amazon archers, rocks and spears.", fights: 9 },
    Place { area: 0x107, scene: 0xff, name: "The Dark Arena", about: "Night. Prisoners, crates, catapults and fences.", fights: 5 },
    Place { area: 0x103, scene: 0xff, name: "The Dark Arena: the Yard", about: "Night. Giants, gladiators and prisoners, with armour to spare.", fights: 5 },
];

/// The place an arena file names, if it is one the maker knows.
pub fn place(a: &Arena) -> Option<&'static Place> {
    PLACES.iter().find(|p| p.area == a.place && p.scene == a.scene)
}

/// Asks the game to load an area (its own door-to-door move), between
/// frames. False: a move is under way.
pub fn go_to(m: &mut crate::Machine, area: u16, scene: u8) -> bool {
    ask_for(&mut crate::debug::RamGuest(&mut m.ram), area, scene)
}

fn ask_for(g: &mut dyn Guest, area: u16, scene: u8) -> bool {
    if g.read_u8(AREA + 0x65) != 0 {
        return false;
    }
    g.write_u8(AREA + 0x66, 0);
    g.write_u8(AREA + 0x67, scene);
    g.write_u16(AREA + 0x68, area);
    g.write_u8(AREA + 0x65, 1);
    true
}

/// Continue after Game Over starts this area again. The game only takes
/// that copy at its story's own steps, so it would go back to the story.
pub(crate) fn continue_here(g: &mut dyn Guest) {
    for i in (0..SAVE_LEN).step_by(4) {
        let v = g.read_u32(SAVE_NOW + i);
        g.write_u32(SAVE_CONTINUE + i, v);
    }
}

/// The fighters stand in line and wait for Cross before the fight may
/// begin.
pub fn lining_up(m: &mut crate::Machine) -> bool {
    let g = &mut crate::debug::RamGuest(&mut m.ram);
    g.read_u8(COLOSSEUM) < 10
}

/// Installs the hooks (no arena set: does nothing).
pub fn install(m: &mut crate::Machine) -> MakerHandle {
    let st: MakerHandle = Arc::default();
    lock(&st).test_fall = std::env::var("SOR_ARENA_FALL").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
    m.hooks.get_or_insert_with(|| Box::new(crate::hooks::Hooks::new())).add(Box::new(MakerHooks { st: st.clone() }));
    st
}

/// Test programs: SOR_ARENA_FILE=F plays an arena file (the area is warped
/// to by the program), SOR_ARENA_EDIT=W shows wave W standing still as the
/// editor does, SOR_ARENA_SLAY=N: one foe falls every N ticks.
pub fn from_env(m: &mut crate::Machine) -> Option<MakerHandle> {
    let p = std::env::var("SOR_ARENA_FILE").ok()?;
    let text = std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("{p}: {e}"));
    let a = Arena::parse(&text).unwrap_or_else(|e| panic!("{p}: {e}"));
    let num = |k: &str| std::env::var(k).ok().and_then(|v| v.parse::<u32>().ok());
    let h = install(m);
    let mut s = lock(&h);
    s.set(a, num("SOR_ARENA_EDIT").map(|w| w as usize));
    s.test_slay = num("SOR_ARENA_SLAY").unwrap_or(0);
    drop(s);
    Some(h)
}

/// What a memory dump of a place holds (picture tests, tools).
pub fn from_ram(ram: &[u8]) -> (Tables, Loaded) {
    let mut r = crate::mem::Ram::new();
    let n = ram.len().min(r.main.len());
    r.main[..n].copy_from_slice(&ram[..n]);
    let g = &mut crate::debug::RamGuest(&mut r);
    (arena_catalog::tables(g), loaded(g))
}
