//! Gladiator's Trial: a roguelite run on top of Survive Together's
//! endless arena waves (`coop_modes`, `Mode::Waves`), for 1 to 4 players.
//!
//! When a wave is cleared the next one is held back ([`ModeState::hold`])
//! while every player picks one of three random abilities (the host draws
//! the card and calls [`TrialState::choose`] / [`TrialState::reroll`]).
//! Every 5th pick offers rare abilities only. Picking an ability again
//! levels it up (up to 3). The run ends when every player is down.
//!
//! The abilities change the game through call hooks, using the game's own
//! systems (its damage numbers, weapon wear, crowd meter, death routine,
//! fire attack attribute, arrows). Nothing is touched while the Trial is
//! off: with `on` false every hook returns at once.
//!
//! Online, every PC runs the whole Trial. The seed and all state here go
//! with the host's game, and a player's pick travels in their input for
//! the frame ([`ask`], [`Machine::trial_asks`]), so every PC makes it on
//! the same frame and a rollback makes it again.
//!
//! [`Machine::trial_asks`]: crate::Machine::trial_asks
//!
//! [`ModeState::hold`]: crate::coop_modes::ModeState::hold

use std::sync::{Arc, Mutex};

use sor_ps2::Ps2F32;
use sor_sim::guest::Guest;

use crate::coop_modes::{self, Mode, ModeHandle};
use crate::hooks::{Call, CallHook, HookCx};

/// `classWORK_MAN::player_move`: once a frame while playing.
pub(crate) const PLAYER_MOVE: u32 = 0x0016_e870;
/// `classAREA::area_init`.
pub(crate) const AREA_INIT: u32 = 0x001e_7250;
/// `classEMNPC_CORE::emnpc_damage_result_check(pEm)`: an enemy's hit is
/// settled (damage from its HIT_WORK[0]).
pub(crate) const DAMAGE_RESULT: u32 = 0x0024_b590;
/// `Pl_life_set(pPl, life, flag)`: every change of a player's life.
pub(crate) const PL_LIFE_SET: u32 = 0x0015_9420;
/// `Pl_move_die(pPl)`: a player's death routine.
const PL_MOVE_DIE: u32 = 0x0016_02d0;
/// `classWEAPON::life_set(this, mode, dmg)`: weapon wear (mode 0 adds).
pub(crate) const WEP_LIFE_SET: u32 = 0x001a_20c0;
/// `classAUDIENCE::cheer_cnt_add(this, ?, cnt)`: the crowd meter fills.
const CHEER_CNT_ADD: u32 = 0x001f_c6a0;
/// `classHIT_MAN::hit_check`: all hits of a frame.
pub(crate) const HIT_CHECK: u32 = 0x0017_2af0;
/// `Wp0b_param_set(type, pParent)`: an arrow leaves a bow.
const ARROW_SET: u32 = 0x0027_1e90;
/// `(pos, rot_y, [0, spd_x, spd_z])`: an arrow's flight from its angle.
const ARROW_FLIGHT: u32 = 0x0013_21f0;
/// `classCHARACTER::weapon_throw_spd_set(this, pObj, pWep, pSpd_y, pSpd_z)`:
/// a thrown weapon or a shot arrow (pObj) leaves `this`.
const THROW_SPD_SET: u32 = 0x001b_5b00;
/// `Weapon_set(id, type, kind, pos, dir_y, status)`: a weapon in the world.
const WEAPON_SET: u32 = 0x0030_8630;
/// `classWEAPON::throw_param_set(this, flag, pObj)`: flag 5 = thrown in
/// from the crowd.
const THROW_PARAM_SET: u32 = 0x001a_25b0;
/// `classEMNPC_CORE::kill_req(this)` (tests: the game's own scripted kill).
const KILL_REQ: u32 = 0x0024_8e50;

// classCHARACTER / classPLAYER
pub(crate) const POS: u32 = 0x90;
pub(crate) const LIFE_MAX: u32 = 0x380;
pub(crate) const LIFE: u32 = 0x382;
pub(crate) const HIT_WORK_PTR: u32 = 0x434;
/// `classCHARACTER::mBurn_flag` (i16, > 0 while burning).
pub(crate) const BURN: u32 = 0x4d8;
/// `classPLAYER::mpWeapon[2]` (right, left hand).
pub(crate) const WEAPONS: [u32; 2] = [0x51c, 0x520];
/// `classCHARACTER::mArrow_num` (i8).
const ARROW_NUM: u32 = 0x5d6;
// HIT_WORK
pub(crate) const HIT_WORK_SIZE: u32 = 0xc0;
pub(crate) const HW_ATTACK_ATTR: u32 = 0x70;
pub(crate) const HW_DAMAGE_RESULT: u32 = 0x6a;
pub(crate) const HW_DAMAGE_WORK: u32 = 0x88;
/// Fire attribute of an attack (`emnpc_damage_result_check` tests it).
pub(crate) const ATTR_FIRE: u64 = 0x28_0000;
// classWEAPON
const WEP_ID: u32 = 2;
/// `classWEAPON::mpOwner` (arrows: who shot them).
const WEP_OWNER: u32 = 0x384;
/// `classWEAPON::mHit` (classHIT; +4 its HIT_WORK pointer).
pub(crate) const WEP_HIT: u32 = 0x4b0;
const WEP_ROT_Y: u32 = 0x3d2;
const WEP_POS0: u32 = 0x3c0;
const WEP_SPD_X: u32 = 0x244;
const WEP_SPD_Z: u32 = 0x248;
/// Weapon id of the bow.
pub const BOW: u8 = 12;

/// Frames the field must stay empty before the picks open.
const CLEAR_GAP: u32 = 60;
/// Bond: heal tick and range.
const BOND_TICK: u64 = 60;
const BOND_RANGE: f64 = 400.0;
/// Wildfire: spread tick and range.
const WILDFIRE_TICK: u64 = 30;
const WILDFIRE_RANGE: f64 = 160.0;
/// Triple Shot: angle between arrows (4096 = full turn).
const SPREAD: i16 = 0xa0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Ability {
    FlamingBlade = 0,
    TripleShot,
    Quiver,
    HeavyHand,
    IronSkin,
    Unbreakable,
    Bloodthirst,
    Vitality,
    SecondWind,
    ParryMaster,
    CrowdFavourite,
    Armoury,
    Wildfire,
    Bond,
}

pub const COUNT: usize = 14;

impl Ability {
    pub const ALL: [Ability; COUNT] = [
        Ability::FlamingBlade,
        Ability::TripleShot,
        Ability::Quiver,
        Ability::HeavyHand,
        Ability::IronSkin,
        Ability::Unbreakable,
        Ability::Bloodthirst,
        Ability::Vitality,
        Ability::SecondWind,
        Ability::ParryMaster,
        Ability::CrowdFavourite,
        Ability::Armoury,
        Ability::Wildfire,
        Ability::Bond,
    ];

    pub fn from_u8(v: u8) -> Option<Ability> {
        Ability::ALL.get(v as usize).copied()
    }

    pub fn name(self) -> &'static str {
        match self {
            Ability::FlamingBlade => "Flaming Blade",
            Ability::TripleShot => "Triple Shot",
            Ability::Quiver => "Quiver",
            Ability::HeavyHand => "Heavy Hand",
            Ability::IronSkin => "Iron Skin",
            Ability::Unbreakable => "Unbreakable",
            Ability::Bloodthirst => "Bloodthirst",
            Ability::Vitality => "Vitality",
            Ability::SecondWind => "Second Wind",
            Ability::ParryMaster => "Parry Master",
            Ability::CrowdFavourite => "Crowd Favourite",
            Ability::Armoury => "Armoury",
            Ability::Wildfire => "Wildfire",
            Ability::Bond => "Bond",
        }
    }

    pub fn parse(s: &str) -> Option<Ability> {
        let k = |t: &str| t.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>().to_ascii_lowercase();
        Ability::ALL.into_iter().find(|a| k(a.name()) == k(s))
    }

    /// What level `lv` (1..=3) does, one line.
    pub fn blurb(self, lv: u8) -> String {
        let lv = lv.clamp(1, 3) as u32;
        match self {
            Ability::FlamingBlade => match lv {
                1 => "Your weapons carry fire: hits set enemies alight.".into(),
                _ => format!("Fire hits, and +{}% damage to burning enemies.", 15 * (lv - 1)),
            },
            Ability::TripleShot => format!("Bows fire {} arrows in a spread.", 1 + 2 * lv),
            Ability::Quiver => format!("Each wave starts with a bow at your feet and +{} arrows.", 5 * lv),
            Ability::HeavyHand => format!("+{}% damage dealt.", 25 * lv),
            Ability::IronSkin => format!("{}% less damage taken.", 20 * lv),
            Ability::Unbreakable => match lv {
                3 => "Your weapons never wear out.".into(),
                _ => format!("Your weapons last {}x as long.", 1 << lv),
            },
            Ability::Bloodthirst => format!("Each kill heals {}% of your life.", 4 * lv),
            Ability::Vitality => format!("+25% max life and a full heal (now +{}%).", 25 * lv),
            Ability::SecondWind => format!("Get back up at half life when you fall ({} left).", lv),
            Ability::ParryMaster => "Parrying on, with the widest timing window.".into(),
            Ability::CrowdFavourite => format!("The crowd meter fills {}x as fast.", lv + 1),
            Ability::Armoury => format!("The crowd throws you a weapon every {} s.", armoury_secs(lv as u8)),
            Ability::Wildfire => "Burning enemies set the enemies near them alight.".into(),
            Ability::Bond => format!("Heal {}% a second near a partner; revive them faster.", lv),
        }
    }

    pub fn max_level(self) -> u8 {
        match self {
            Ability::ParryMaster | Ability::Wildfire => 1,
            _ => 3,
        }
    }

    /// Offered on rare picks (every 5th) only.
    pub fn rare(self) -> bool {
        matches!(self, Ability::FlamingBlade | Ability::TripleShot | Ability::SecondWind | Ability::Wildfire | Ability::Armoury)
    }
}

fn armoury_secs(lv: u8) -> u32 {
    match lv {
        0 | 1 => 20,
        2 => 15,
        _ => 10,
    }
}

/// What a player's input asks of the pick card, packed into 16 bits.
pub mod ask {
    /// The player is not there (dropped out): picks go on without them.
    pub const AWAY: u16 = 0xffff;
    /// `cmd` of a [`pack`]ed ask: just the cursor.
    pub const LOOK: u8 = 0;
    /// Take card 0..2: `TAKE + slot`.
    pub const TAKE: u8 = 1;
    /// Swap the three cards.
    pub const REROLL: u8 = 4;

    /// `cursor` 0..3 (3: the reroll button), what to do, and the card it
    /// is meant for: the number of picks made before it and the rerolls
    /// left. An ask that comes for another card is ignored, so it can be
    /// sent again every frame until the card closes.
    pub fn pack(cursor: u8, cmd: u8, picks: u32, rerolls: u8) -> u16 {
        1 << 15 | (rerolls as u16 & 3) << 11 | (picks as u16 & 0x3f) << 5 | (cmd as u16 & 7) << 2 | cursor as u16 & 3
    }

    /// (cursor, cmd, picks, rerolls); `None`: nothing asked.
    pub fn unpack(v: u16) -> Option<(u8, u8, u8, u8)> {
        (v & 1 << 15 != 0 && v != AWAY).then_some(((v & 3) as u8, (v >> 2 & 7) as u8, (v >> 5 & 0x3f) as u8, (v >> 11 & 3) as u8))
    }
}

/// The run as both sides see it.
#[derive(Debug, Clone, Default)]
pub struct TrialState {
    /// A Trial run is armed (the host sets it with Survive's waves).
    pub on: bool,
    /// Players in the run (1..4), counted once the fight is up.
    pub players: u8,
    /// Ability levels per player.
    pub levels: [[u8; COUNT]; 4],
    /// The pick card is up.
    pub picking: bool,
    /// This pick offers rare abilities.
    pub rare: bool,
    /// Offers per player (ability ids; 0xff = nothing more to offer).
    pub offers: [[u8; 3]; 4],
    /// Each player's choice this pick (0..2), once made.
    pub chosen: [Option<u8>; 4],
    /// Where each player's cursor is, online (0..2 a card, 3 the reroll
    /// button); on one PC the card's own input keeps it.
    pub cursors: [u8; 4],
    /// Rerolls left per player this run.
    pub rerolls: [u8; 4],
    /// Picks made so far (per run).
    pub picks: u32,
    /// The wave count (`ModeState::wave`) at which the next pick opens.
    next_pick_wave: u32,
    /// Second Wind uses left, per player.
    pub second_wind: [u8; 4],
    /// Kills per player this run.
    pub kills: [u32; 4],
    /// Best wave reached (host keeps it between runs).
    pub best: u32,
    /// The run ended (everyone down): the wave reached.
    pub over: Option<u32>,
    /// Waves cleared so far (copy of the mode's count, for the host).
    pub wave: u32,
    seed: u64,
    quiet: u32,
    frame: u64,
    /// Waves cleared at the last frame (a new wave started when it grows).
    last_wave: u32,
    /// Picks waiting to change the game (next frame, inside the guest).
    pending: Vec<(u8, Ability)>,
    /// Frames to the next Armoury throw, per player.
    armoury: [u32; 4],
    /// Quiver: the wave (+1) whose arrows each player has had.
    quiver_wave: [u32; 4],
    /// Tests: pick the first card for everyone after this many frames.
    pub test_auto: Option<u32>,
    /// Tests: every N frames one standing enemy dies (the game's own
    /// scripted kill).
    pub test_slay: Option<u32>,
    /// Tests: log every enemy damage settle and player life change.
    pub probe: bool,
    /// Tests: abilities given once the fight is up, 40 frames in.
    pub test_give: Vec<(usize, Ability)>,
    /// Tests: at this run frame player 1 takes a fatal blow.
    pub test_down: Option<u64>,
    /// Tests: at this run frame player 1 stands on a bow lying about.
    pub test_tp_bow: Option<u64>,
    /// Tests: at this run frame player 1 looses an arrow.
    pub test_shoot: Option<u64>,
    pub log: Vec<String>,
}

impl TrialState {
    /// A new run: everything but the best wave and test switches cleared.
    pub fn start(&mut self, seed: u64) {
        let keep = (self.best, self.test_auto, self.test_slay, std::mem::take(&mut self.log));
        *self = TrialState { on: true, seed: seed | 1, rerolls: [1; 4], ..Default::default() };
        (self.best, self.test_auto, self.test_slay, self.log) = keep;
        crate::parry::global().force(None);
        self.probe = std::env::var_os("SOR_TRIAL_PROBE").is_some();
        let env = |k: &str| std::env::var(k).ok().and_then(|v| v.parse::<u64>().ok());
        self.test_down = env("SOR_TRIAL_DOWN");
        self.test_tp_bow = env("SOR_TRIAL_TP_BOW");
        self.test_shoot = env("SOR_TRIAL_SHOOT");
        self.test_slay = self.test_slay.or(env("SOR_TRIAL_SLAY").map(|v| v as u32));
        self.test_auto = self.test_auto.or(env("SOR_TRIAL_AUTO").map(|v| v as u32));
    }

    /// Off: the run is gone, and Parry Master's timing with it.
    pub fn stop(&mut self) {
        if self.on {
            crate::parry::global().force(None);
        }
        let keep = (self.best, self.test_auto, self.test_slay, std::mem::take(&mut self.log));
        *self = TrialState::default();
        (self.best, self.test_auto, self.test_slay, self.log) = keep;
    }

    /// Tests and debug: player `p` gets one level of `a` now.
    pub fn give(&mut self, p: usize, a: Ability) {
        if p < 4 {
            self.levels[p][a as usize] = (self.levels[p][a as usize] + 1).min(a.max_level());
            self.pending.push((p as u8, a));
        }
    }

    pub fn level(&self, p: usize, a: Ability) -> u8 {
        self.levels.get(p).map_or(0, |l| l[a as usize])
    }

    /// Highest level of `a` among the players.
    pub fn top(&self, a: Ability) -> u8 {
        (0..self.players.max(1) as usize).map(|p| self.level(p, a)).max().unwrap_or(0)
    }

    /// Player `p` takes card `slot` (0..2) of their offer.
    pub fn choose(&mut self, p: usize, slot: u8) -> bool {
        if !self.picking || p >= self.players as usize || self.chosen[p].is_some() || slot > 2 {
            return false;
        }
        let Some(a) = Ability::from_u8(self.offers[p][slot as usize]) else { return false };
        self.chosen[p] = Some(slot);
        self.levels[p][a as usize] = (self.levels[p][a as usize] + 1).min(a.max_level());
        self.pending.push((p as u8, a));
        self.log.push(format!("TRIAL p{} picks {} (lv {})", p + 1, a.name(), self.levels[p][a as usize]));
        true
    }

    /// Player `p` swaps their three cards for three new ones (once a run).
    pub fn reroll(&mut self, p: usize) -> bool {
        if !self.picking || p >= self.players as usize || self.chosen[p].is_some() || self.rerolls[p] == 0 {
            return false;
        }
        self.rerolls[p] -= 1;
        self.offers[p] = self.deal(p, 0x5eed + self.rerolls[p] as u64 * 7919 + 1);
        self.log.push(format!("TRIAL p{} rerolls", p + 1));
        true
    }

    /// What player `p`'s input asks this frame (see [`ask`]). Online every
    /// PC calls this alike.
    pub fn asked(&mut self, p: usize, v: u16) {
        if !self.picking || p >= self.players as usize {
            return;
        }
        if v == ask::AWAY {
            // Nobody there to pick: the first card, so the others go on
            // and the player has an ability to come back to.
            self.choose(p, 0);
            return;
        }
        let Some((cursor, cmd, picks, rerolls)) = ask::unpack(v) else { return };
        if picks != (self.picks & 0x3f) as u8 {
            return;
        }
        self.cursors[p] = cursor;
        match cmd {
            ask::REROLL if rerolls == self.rerolls[p] => {
                self.reroll(p);
            }
            c if (ask::TAKE..ask::TAKE + 3).contains(&c) && rerolls == self.rerolls[p] => {
                self.choose(p, c - ask::TAKE);
            }
            _ => {}
        }
    }

    /// Every seated player has picked.
    pub fn all_chosen(&self) -> bool {
        (0..self.players as usize).all(|p| self.chosen[p].is_some() || self.offers[p][0] == 0xff)
    }

    fn rand(&self, salt: u64) -> u64 {
        // splitmix64 of seed, pick number and salt: the same run gives the
        // same cards (rollback, tests).
        let mut z = self.seed ^ (self.picks as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ salt.wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// Three different abilities player `p` can still take.
    fn deal(&self, p: usize, salt: u64) -> [u8; 3] {
        let coop = self.players > 1;
        let fire = (0..self.players.max(1) as usize).any(|k| self.level(k, Ability::FlamingBlade) > 0);
        let ok = |a: Ability, rare_only: bool| {
            self.level(p, a) < a.max_level()
                && (coop || a != Ability::Bond)
                && (a != Ability::Wildfire || fire)
                && (!rare_only || a.rare())
        };
        let mut pool: Vec<Ability> = Ability::ALL.into_iter().filter(|&a| ok(a, self.rare)).collect();
        if pool.len() < 3 && self.rare {
            // Rare ones used up: fill from the rest.
            pool.extend(Ability::ALL.into_iter().filter(|&a| ok(a, false) && !a.rare()));
        }
        let mut out = [0xffu8; 3];
        for (i, o) in out.iter_mut().enumerate() {
            if pool.is_empty() {
                break;
            }
            let k = (self.rand(salt.wrapping_add(p as u64 * 31 + i as u64)) % pool.len() as u64) as usize;
            *o = pool.remove(k) as u8;
        }
        out
    }

    /// Opens the pick card for every player.
    fn open(&mut self) {
        self.rare = (self.picks + 1) % 5 == 0;
        self.chosen = [None; 4];
        self.cursors = [0; 4];
        for p in 0..4 {
            self.offers[p] = if p < self.players as usize { self.deal(p, 0) } else { [0xff; 3] };
        }
        self.picking = true;
        let names: Vec<Vec<&str>> = (0..self.players as usize)
            .map(|p| self.offers[p].iter().filter_map(|&a| Ability::from_u8(a)).map(Ability::name).collect())
            .collect();
        self.log.push(format!("TRIAL pick {} open (wave {} cleared{}): {:?}", self.picks + 1, self.wave, if self.rare { ", rare" } else { "" }, names));
    }
}

pub type TrialHandle = Arc<Mutex<TrialState>>;

pub fn lock(h: &TrialHandle) -> std::sync::MutexGuard<'_, TrialState> {
    h.lock().unwrap_or_else(|e| e.into_inner())
}

/// Which player (0..3) is behind model `w`: the player, a weapon in their
/// hands, or something they shot (an arrow's owner).
pub(crate) fn player_of(g: &mut dyn Guest, w: u32) -> Option<usize> {
    if w == 0 {
        return None;
    }
    let ps = crate::coop::real_players(g);
    let owner = g.read_u32(w + WEP_OWNER);
    for (k, &p) in ps.iter().enumerate() {
        if p == 0 {
            continue;
        }
        if p == w || WEAPONS.iter().any(|&o| g.read_u32(p + o) == w) {
            return Some(k);
        }
    }
    // A thrown or shot weapon: its owner, when that is a player.
    if owner != 0 && owner != w {
        return ps.iter().position(|&p| p != 0 && p == owner);
    }
    None
}

pub(crate) fn slot_of(g: &mut dyn Guest, pl: u32) -> Option<usize> {
    crate::coop::real_players(g).iter().position(|&p| p != 0 && p == pl)
}

pub(crate) fn scale(v: i32, pct: i32) -> i32 {
    let r = (v as i64 * pct as i64 / 100) as i32;
    if v != 0 && r == 0 {
        v.signum()
    } else {
        r
    }
}

pub(crate) fn dist2(g: &mut dyn Guest, a: u32, b: u32) -> f64 {
    let dx = g.read_f32(a + POS).to_f64() - g.read_f32(b + POS).to_f64();
    let dz = g.read_f32(a + POS + 8).to_f64() - g.read_f32(b + POS + 8).to_f64();
    dx * dx + dz * dz
}

pub(crate) fn heal(g: &mut dyn Guest, pl: u32, amount: i32) {
    let (life, max) = (g.read_i16(pl + LIFE) as i32, g.read_i16(pl + LIFE_MAX) as i32);
    if life < 0 || amount <= 0 {
        return;
    }
    g.write_u16(pl + LIFE, (life + amount).min(max) as i16 as u16);
}

/// The enemies standing (both lists): their works.
pub(crate) fn standing_enemies(g: &mut dyn Guest) -> Vec<u32> {
    let mut v = Vec::new();
    for head in [crate::enemies::EM_LIST, crate::enemies::NPC_LIST] {
        let mut p = g.read_u32(head);
        let mut n = 0;
        while p != 0 && n < 512 {
            let w = g.read_u32(p + 4);
            if w != 0 && g.read_i16(w + LIFE) > 0 && g.read_u8(w + 3) & 8 == 0 {
                v.push(w);
            }
            p = g.read_u32(p);
            n += 1;
        }
    }
    v
}

struct TrialHooks {
    st: TrialHandle,
    modes: ModeHandle,
    /// Enemy life before its damage settled, and the player behind the hit.
    settling: Vec<(u32, i16, Option<usize>)>,
    /// Weapons' attack attributes changed for the running hit_check.
    saved_attr: Vec<(u32, u64)>,
    /// Inside our own extra arrow calls.
    in_arrow: bool,
}

impl TrialHooks {
    fn frame(&mut self, g: &mut dyn Guest, asks: [u16; 4]) {
        let (mode, mwave, fight) = {
            let m = coop_modes::lock_pub(&self.modes);
            (m.mode, m.wave, m.fight_started())
        };
        let mut s = lock(&self.st);
        if !s.on || mode != Mode::Waves {
            return;
        }
        s.frame += 1;
        s.wave = mwave;
        let ps = crate::coop::real_players(g);
        let n = ps.iter().take_while(|&&w| w != 0).count() as u8;
        if n > s.players {
            s.players = n;
        }
        if s.test_tp_bow == Some(s.frame) {
            // Tests: player 1 stands on the nearest bow lying about.
            let mut p = g.read_u32(crate::enemies::WORK_MAN + 0x10);
            while p != 0 {
                let w = g.read_u32(p + 4);
                if w != 0 && g.read_u8(w + WEP_ID) == BOW {
                    let at = [g.read_f32(w + WEP_POS0), g.read_f32(w + WEP_POS0 + 4), g.read_f32(w + WEP_POS0 + 8)];
                    crate::coop::put(g, ps[0], at);
                    s.log.push(format!("TRIAL test: p1 to bow {w:x} at {:?} status {}", at.map(|v| v.to_f64() as i32), g.read_u8(w + 0x18)));
                    break;
                }
                p = g.read_u32(p);
            }
        }
        if s.test_shoot == Some(s.frame) && ps[0] != 0 {
            // Tests: player 1 looses an arrow as the game's bow attack does.
            drop(s);
            let w = g.call(ARROW_SET, &[1, ps[0] as u64], &[]).0 as u32;
            // Hooks do not see calls made from a hook: as the game's call.
            let call = Call { addr: ARROW_SET, caller: 0, int: vec![1, ps[0] as u64], float: Vec::new(), ret: Some((w as u64, Ps2F32::ZERO)) };
            self.extra_arrows(g, &call, w);
            s = lock(&self.st);
            s.log.push(format!("TRIAL test: arrow {w:x}"));
        }
        if s.test_down == Some(s.frame) && ps[0] != 0 {
            drop(s);
            // Everyone falls, one after the other's blow.
            for &p in ps.iter().filter(|&&p| p != 0) {
                crate::coop::knock_down(g, p);
            }
            s = lock(&self.st);
            s.log.push("TRIAL test: every player struck down".into());
        }
        if s.probe && s.frame % 120 == 0 {
            for k in 0..n as usize {
                let pl = ps[k];
                let (l, m, b, r1, a) = (g.read_i16(pl + LIFE), g.read_i16(pl + LIFE_MAX), g.read_i16(pl + BURN), g.read_u8(pl + 0x15), g.read_i8(pl + ARROW_NUM));
                let (wr, wl) = (g.read_u32(pl + WEAPONS[0]), g.read_u32(pl + WEAPONS[1]));
                let (ir, il) = (if wr != 0 { g.read_u8(wr + WEP_ID) } else { 0xff }, if wl != 0 { g.read_u8(wl + WEP_ID) } else { 0xff });
                s.log.push(format!("TRIAL probe p{} life {l}/{m} burn {b} rno1 {r1:x} arrows {a} hands {ir} {il} parry {}", k + 1, crate::parry::global().timing() as u32));
            }
        }
        // Picks made last frame change the game now (once the fight is up:
        // an area start would undo them).
        if fight && s.frame >= 40 && !s.test_give.is_empty() {
            for (p, a) in std::mem::take(&mut s.test_give) {
                s.give(p, a);
            }
        }
        let pending = if fight { std::mem::take(&mut s.pending) } else { Vec::new() };
        for (p, a) in pending {
            let pl = ps[p as usize];
            if pl == 0 {
                continue;
            }
            match a {
                Ability::Vitality => {
                    let max = g.read_i16(pl + LIFE_MAX) as i32;
                    let new = (max * 125 / 100).min(i16::MAX as i32);
                    g.write_u16(pl + LIFE_MAX, new as i16 as u16);
                    if g.read_i16(pl + LIFE) >= 0 {
                        g.write_u16(pl + LIFE, new as i16 as u16);
                    }
                    s.log.push(format!("TRIAL p{} life max {max} -> {new}", p + 1));
                }
                Ability::SecondWind => s.second_wind[p as usize] += 1,
                Ability::Quiver => {
                    drop(s);
                    self.give_bow(g, p as usize, pl);
                    s = lock(&self.st);
                }
                _ => {}
            }
        }
        // Parry Master: the widest window while anyone has it.
        crate::parry::global().force((s.top(Ability::ParryMaster) > 0).then_some(crate::parry::Timing::Generous));
        // The run is over once every player is down (those who dropped
        // out of an online game do not count).
        let here: Vec<usize> = (0..n as usize).filter(|&k| asks[k] != ask::AWAY).collect();
        if !here.is_empty() && s.over.is_none() && here.iter().all(|&k| crate::coop::is_down(g, ps[k])) {
            let has_wind = here.iter().any(|&k| s.second_wind[k] > 0);
            if !has_wind {
                let w = s.wave;
                s.over = Some(w);
                s.best = s.best.max(w);
                let best = s.best;
                s.log.push(format!("TRIAL over at wave {w} (best {best})"));
            }
        }
        // A new wave walked in: per-wave gifts.
        if mwave > s.last_wave {
            s.last_wave = mwave;
            let quiver: Vec<usize> = (0..n as usize).filter(|&k| s.level(k, Ability::Quiver) > 0).collect();
            drop(s);
            for k in quiver {
                self.give_bow(g, k, ps[k]);
            }
            s = lock(&self.st);
        }
        // Quiver: arrows once a wave, as soon as a bow is in hand (the game
        // keeps the count only while one is).
        for k in 0..n as usize {
            let lv = s.level(k, Ability::Quiver) as i32;
            if lv == 0 || s.quiver_wave[k] == mwave + 1 {
                continue;
            }
            let pl = ps[k];
            let bow = WEAPONS.iter().any(|&o| {
                let w = g.read_u32(pl + o);
                w != 0 && g.read_u8(w + WEP_ID) == BOW
            });
            if bow {
                s.quiver_wave[k] = mwave + 1;
                let a = (g.read_u8(pl + ARROW_NUM) as i8 as i32 + 5 * lv).clamp(0, 99);
                g.write_u8(pl + ARROW_NUM, a as u8);
                s.log.push(format!("TRIAL p{} quiver: {a} arrows", k + 1));
            }
        }
        // Tests: the game's own scripted kill on one standing enemy.
        if let Some(every) = s.test_slay.filter(|&e| e > 0) {
            if s.frame % every as u64 == 0 && !s.picking {
                if let Some(&em) = standing_enemies(g).first() {
                    drop(s);
                    // A kill through the damage path credits player 1.
                    let r = g.call(KILL_REQ, &[em as u64], &[]).0;
                    s = lock(&self.st);
                    s.log.push(format!("TRIAL test slay {em:x} -> {r}"));
                }
            }
        }
        // The field cleared: picks open and the next wave waits.
        let empty = crate::enemies::alive(g) == 0;
        if !s.picking && fight && empty && mwave >= s.next_pick_wave && s.over.is_none() {
            s.quiet += 1;
            if s.quiet >= CLEAR_GAP {
                s.quiet = 0;
                if s.players == 0 {
                    s.players = n.max(1);
                }
                s.open();
            }
        } else if !s.picking {
            s.quiet = 0;
        }
        if s.picking {
            if let Some(t) = s.test_auto {
                s.quiet += 1;
                if s.quiet >= t {
                    for p in 0..s.players as usize {
                        s.choose(p, 0);
                    }
                }
            }
            for (p, &a) in asks.iter().enumerate() {
                s.asked(p, a);
            }
            if s.all_chosen() {
                s.picking = false;
                s.picks += 1;
                s.quiet = 0;
                s.next_pick_wave = mwave + 1;
                s.log.push(format!("TRIAL picks done, wave {} next", mwave + 1));
            }
        }
        let hold = s.picking;
        // Bond: partners close together heal.
        if n > 1 && s.frame % BOND_TICK == 0 {
            for k in 0..n as usize {
                let lv = s.level(k, Ability::Bond) as i32;
                if lv == 0 || g.read_i16(ps[k] + LIFE) < 0 {
                    continue;
                }
                let near = (0..n as usize).any(|o| o != k && g.read_i16(ps[o] + LIFE) >= 0 && dist2(g, ps[k], ps[o]) <= BOND_RANGE * BOND_RANGE);
                if near {
                    let max = g.read_i16(ps[k] + LIFE_MAX) as i32;
                    let before = g.read_i16(ps[k] + LIFE);
                    heal(g, ps[k], (max * lv / 100).max(1));
                    if s.probe {
                        let now = g.read_i16(ps[k] + LIFE);
                        s.log.push(format!("TRIAL probe bond p{} {before} -> {now}", k + 1));
                    }
                }
            }
        }
        // Armoury: a weapon from the crowd now and then.
        let mut throws = Vec::new();
        for k in 0..n as usize {
            let lv = s.level(k, Ability::Armoury);
            if lv == 0 || g.read_i16(ps[k] + LIFE) < 0 {
                continue;
            }
            if s.armoury[k] == 0 {
                s.armoury[k] = armoury_secs(lv) * 60;
                throws.push(k);
            }
            s.armoury[k] -= 1;
        }
        // Wildfire: fire spreads between enemies.
        let wildfire = s.top(Ability::Wildfire) > 0 && s.frame % WILDFIRE_TICK == 0;
        drop(s);
        coop_modes::lock_pub(&self.modes).hold = hold;
        for k in throws {
            self.throw_weapon(g, k, ps[k]);
        }
        if wildfire {
            self.spread_fire(g);
        }
    }

    /// Quiver: a bow at the player's feet (none if one is already in hand)
    /// and arrows.
    fn give_bow(&mut self, g: &mut dyn Guest, k: usize, pl: u32) {
        let lv = lock(&self.st).level(k, Ability::Quiver) as i32;
        if lv == 0 || pl == 0 {
            return;
        }
        let holding = WEAPONS.iter().any(|&o| {
            let w = g.read_u32(pl + o);
            w != 0 && g.read_u8(w + WEP_ID) == BOW
        });
        let mut w = 0;
        if !holding {
            w = self.weapon_at(g, pl, BOW, 40.0, false);
        }
        lock(&self.st).log.push(format!("TRIAL p{} quiver: bow {w:x} (held {holding})", k + 1));
    }

    /// A weapon by the player: `Weapon_set` at their position (moved
    /// `ahead` along x), thrown in from the crowd when `thrown`.
    fn weapon_at(&mut self, g: &mut dyn Guest, pl: u32, id: u8, ahead: f32, thrown: bool) -> u32 {
        weapon_at(g, pl, id, ahead, thrown)
    }

    /// Armoury: a weapon the arena already uses (so its model is loaded),
    /// thrown in like the crowd's.
    fn throw_weapon(&mut self, g: &mut dyn Guest, k: usize, pl: u32) {
        let ids = arena_weapon_ids(g);
        if ids.is_empty() {
            return;
        }
        let pick = {
            let s = lock(&self.st);
            ids[(s.rand(0xa4u64 + s.frame) % ids.len() as u64) as usize]
        };
        let w = self.weapon_at(g, pl, pick, 60.0, true);
        lock(&self.st).log.push(format!("TRIAL p{} armoury: weapon id {pick} -> {w:x}", k + 1));
    }

    fn spread_fire(&mut self, g: &mut dyn Guest) {
        let ens = standing_enemies(g);
        let burning: Vec<(u32, i16)> = ens.iter().map(|&e| (e, g.read_i16(e + BURN))).filter(|&(_, b)| b > 0).collect();
        let mut lit = 0;
        for &e in &ens {
            if g.read_i16(e + BURN) > 0 {
                continue;
            }
            if let Some(&(_, b)) = burning.iter().find(|&&(f, _)| dist2(g, f, e) <= WILDFIRE_RANGE * WILDFIRE_RANGE) {
                g.write_u16(e + BURN, b as u16);
                lit += 1;
            }
        }
        if lit > 0 {
            lock(&self.st).log.push(format!("TRIAL wildfire: {lit} caught fire"));
        }
    }

    /// Triple Shot: after an arrow leaves a player's bow, more arrows at
    /// angles either side.
    fn extra_arrows(&mut self, g: &mut dyn Guest, call: &Call, first: u32) {
        let parent = call.int.get(1).copied().unwrap_or(0) as u32;
        let Some(k) = slot_of(g, parent) else { return };
        let lv = lock(&self.st).level(k, Ability::TripleShot) as i16;
        if lv == 0 || first == 0 {
            return;
        }
        let rot = g.read_i16(first + WEP_ROT_Y);
        let mut made = 0;
        self.in_arrow = true;
        for i in 1..=lv {
            for side in [-1i16, 1] {
                let w = g.call(ARROW_SET, &call.int, &call.float).0 as u32;
                if w == 0 {
                    continue;
                }
                let r = rot.wrapping_add(side * i * SPREAD) & 0xfff;
                g.write_u16(w + WEP_ROT_Y, r as u16);
                let (sx, sz) = (g.read_f32(w + WEP_SPD_X), g.read_f32(w + WEP_SPD_Z));
                g.call(ARROW_FLIGHT, &[(w + WEP_POS0) as u64, r as i64 as u64], &[Ps2F32::ZERO, sx, sz]);
                made += 1;
            }
        }
        self.in_arrow = false;
        lock(&self.st).log.push(format!("TRIAL p{} triple shot: +{made} arrows", k + 1));
    }
}

/// A weapon `id` at player `pl`, `ahead` units along x; `thrown`: as
/// the crowd throws one in.
pub(crate) fn weapon_at(g: &mut dyn Guest, pl: u32, id: u8, ahead: f32, thrown: bool) -> u32 {
    // Weapon_set copies the position (a 4-float vector) from the
    // player's own mPos; the weapon is moved ahead after.
    let dir = g.read_i16(pl + 0xb2) as i64 as u64;
    let w = g.call(WEAPON_SET, &[id as u64, 0, 0, (pl + POS) as u64, dir, 0], &[]).0 as u32;
    if w == 0 {
        return 0;
    }
    let x = g.read_f32(w + WEP_POS0).to_f64() as f32 + ahead;
    g.write_f32(w + WEP_POS0, Ps2F32::from_f32_bits(x));
    if thrown {
        g.call(THROW_PARAM_SET, &[w as u64, 5, 0], &[]);
    }
    w
}

/// Weapon ids lying in the arena or held by anyone now (their models are
/// loaded): the work manager's weapon list.
pub(crate) fn arena_weapon_ids(g: &mut dyn Guest) -> Vec<u8> {
    let mut ids = Vec::new();
    let mut p = g.read_u32(crate::enemies::WORK_MAN + 0x10);
    let mut n = 0;
    while p != 0 && n < 256 {
        let w = g.read_u32(p + 4);
        if w != 0 {
            let id = g.read_u8(w + WEP_ID);
            // Arrows, and the game's special ids, are not weapons to hold.
            if !matches!(id, 0 | 11 | 13 | 253 | 252) && !ids.contains(&id) {
                ids.push(id);
            }
        }
        p = g.read_u32(p);
        n += 1;
    }
    ids.sort_unstable();
    ids
}

impl CallHook for TrialHooks {
    fn name(&self) -> &str {
        "trial"
    }

    fn net_save(&self, w: &mut sor_platform::Writer) -> bool {
        let s = lock(&self.st);
        w.bool(s.on);
        w.u8(s.players);
        for p in &s.levels {
            for v in p {
                w.u8(*v);
            }
        }
        w.bool(s.picking);
        w.bool(s.rare);
        for p in &s.offers {
            for v in p {
                w.u8(*v);
            }
        }
        for c in &s.chosen {
            w.u8(c.unwrap_or(0xff));
        }
        for v in s.rerolls.iter().chain(&s.second_wind) {
            w.u8(*v);
        }
        w.u32(s.picks);
        w.u32(s.next_pick_wave);
        for v in s.kills.iter().chain(&s.armoury).chain(&s.quiver_wave) {
            w.u32(*v);
        }
        w.u32(s.over.map_or(u32::MAX, |v| v));
        w.u64(s.seed);
        w.u32(s.quiet);
        w.u64(s.frame);
        w.u32(s.last_wave);
        w.u32(s.wave);
        for v in s.cursors {
            w.u8(v);
        }
        w.len(s.pending.len());
        for &(p, a) in &s.pending {
            w.u8(p);
            w.u8(a as u8);
        }
        // Tests: the host's go for everyone.
        w.u32(s.test_auto.unwrap_or(u32::MAX));
        w.u32(s.test_slay.unwrap_or(0));
        w.u64(s.test_down.unwrap_or(0));
        true
    }

    fn net_load(&mut self, r: &mut sor_platform::Reader<'_>) -> Result<(), sor_platform::SnapError> {
        let mut s = lock(&self.st);
        s.on = r.bool()?;
        s.players = r.u8()?;
        for p in 0..4 {
            for a in 0..COUNT {
                s.levels[p][a] = r.u8()?;
            }
        }
        s.picking = r.bool()?;
        s.rare = r.bool()?;
        for p in 0..4 {
            for i in 0..3 {
                s.offers[p][i] = r.u8()?;
            }
        }
        for p in 0..4 {
            s.chosen[p] = match r.u8()? {
                0xff => None,
                v => Some(v),
            };
        }
        for p in 0..4 {
            s.rerolls[p] = r.u8()?;
        }
        for p in 0..4 {
            s.second_wind[p] = r.u8()?;
        }
        s.picks = r.u32()?;
        s.next_pick_wave = r.u32()?;
        for p in 0..4 {
            s.kills[p] = r.u32()?;
        }
        for p in 0..4 {
            s.armoury[p] = r.u32()?;
        }
        for p in 0..4 {
            s.quiver_wave[p] = r.u32()?;
        }
        s.over = match r.u32()? {
            u32::MAX => None,
            v => Some(v),
        };
        s.seed = r.u64()?;
        s.quiet = r.u32()?;
        s.frame = r.u64()?;
        s.last_wave = r.u32()?;
        s.wave = r.u32()?;
        for p in 0..4 {
            s.cursors[p] = r.u8()?;
        }
        s.pending.clear();
        for _ in 0..r.len(256)? {
            let (p, a) = (r.u8()?, r.u8()?);
            if let (true, Some(a)) = (p < 4, Ability::from_u8(a)) {
                s.pending.push((p, a));
            }
        }
        s.test_auto = Some(r.u32()?).filter(|&v| v != u32::MAX);
        s.test_slay = Some(r.u32()?).filter(|&v| v != 0);
        s.test_down = Some(r.u64()?).filter(|&v| v != 0);
        Ok(())
    }

    fn rewind_save(&self) -> Option<Box<dyn std::any::Any + Send>> {
        let mut s = lock(&self.st).clone();
        s.log = Vec::new();
        Some(Box::new(s))
    }

    fn rewind_load(&mut self, state: &(dyn std::any::Any + Send)) {
        if let Some(s) = state.downcast_ref::<TrialState>() {
            let mut st = lock(&self.st);
            let log = std::mem::take(&mut st.log);
            *st = TrialState { log, ..s.clone() };
        }
    }

    fn addrs(&self) -> Vec<u32> {
        let mut v = vec![PLAYER_MOVE, AREA_INIT, DAMAGE_RESULT, PL_LIFE_SET, PL_MOVE_DIE, WEP_LIFE_SET, CHEER_CNT_ADD, HIT_CHECK, ARROW_SET];
        if std::env::var_os("SOR_TRIAL_MALLOC").is_some() {
            v.push(0x0016_f040);
            v.push(THROW_SPD_SET);
        }
        v
    }

    fn before(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
        if !lock(&self.st).on {
            return;
        }
        let arg = |i: usize| call.int.get(i).copied().unwrap_or(0);
        let asks = if call.addr == PLAYER_MOVE { cx.with_machine(|m| { let a = m.trial_asks; (m, a) }) } else { [0; 4] };
        let g = cx.guest();
        match call.addr {
            PLAYER_MOVE => self.frame(g, asks),
            AREA_INIT => {
                // A Continue or a new area: the waves start again, and so
                // does the pick count (levels stay).
                let mut s = lock(&self.st);
                s.picking = false;
                s.next_pick_wave = 0;
                s.last_wave = 0;
                s.quiet = 0;
            }
            DAMAGE_RESULT => {
                let em = arg(0) as u32;
                let hw = g.read_u32(em + HIT_WORK_PTR);
                let dw = if hw != 0 { g.read_u32(hw + HW_DAMAGE_WORK) } else { 0 };
                let by = player_of(g, dw);
                let life = g.read_i16(em + LIFE);
                if let (Some(k), true) = (by, hw != 0) {
                    let s = lock(&self.st);
                    let mut pct = 100 + 25 * s.level(k, Ability::HeavyHand) as i32;
                    let fb = s.level(k, Ability::FlamingBlade) as i32;
                    if fb > 1 && g.read_i16(em + BURN) > 0 {
                        pct += 15 * (fb - 1);
                    }
                    drop(s);
                    if pct != 100 {
                        let d = g.read_u16(hw + HW_DAMAGE_RESULT) as i32;
                        let nd = scale(d, pct).min(u16::MAX as i32);
                        g.write_u16(hw + HW_DAMAGE_RESULT, nd as u16);
                    }
                }
                if lock(&self.st).probe && hw != 0 && g.read_u16(hw + HW_DAMAGE_RESULT) != 0 {
                    let (d, a, b) = (g.read_u16(hw + HW_DAMAGE_RESULT), g.read_u64(hw + 0x78), g.read_i16(em + BURN));
                    let (grp, id, own, par) = (g.read_u8(dw + 1), g.read_u8(dw + 2), g.read_u32(dw + WEP_OWNER), g.read_u32(dw + 0x388));
                    let p1 = crate::coop::real_players(g)[0];
                    let (r, l) = (g.read_u32(p1 + 0x51c), g.read_u32(p1 + 0x520));
                    lock(&self.st).log.push(format!("TRIAL probe hit {em:x} by {by:?} life {life} dmg {d} attr {a:x} burn {b} dw {dw:x} grp {grp} id {id} own {own:x} par {par:x} p1 {p1:x} hands {r:x} {l:x}"));
                }
                self.settling.push((em, life, by));
            }
            PL_LIFE_SET => {
                let (pl, life, flag) = (arg(0) as u32, arg(1) as i32, arg(2) as i32);
                if life >= 0 || flag < 0 {
                    return;
                }
                let Some(k) = slot_of(g, pl) else { return };
                let lv = lock(&self.st).level(k, Ability::IronSkin) as i32;
                if lock(&self.st).probe {
                    lock(&self.st).log.push(format!("TRIAL probe p{} life {life} iron {lv}", k + 1));
                }
                if lv > 0 && call.int.len() > 1 {
                    call.int[1] = scale(life, 100 - 20 * lv) as i64 as u64;
                }
            }
            PL_MOVE_DIE => {
                // Second Wind: lying on the ground, back up at half life.
                let pl = arg(0) as u32;
                if g.read_u8(pl + 0x16) != 2 {
                    return;
                }
                let Some(k) = slot_of(g, pl) else { return };
                let mut s = lock(&self.st);
                if s.second_wind[k] > 0 {
                    s.second_wind[k] -= 1;
                    let left = s.second_wind[k];
                    s.log.push(format!("TRIAL p{} second wind ({left} left)", k + 1));
                    drop(s);
                    let max = g.read_i16(pl + LIFE_MAX);
                    crate::coop::stand_up(g, pl, (max / 2).max(1));
                    call.ret = Some((0, Ps2F32::ZERO));
                    return;
                }
                // Bond: a partner with Bond standing close revives faster.
                let n = s.players as usize;
                let lv: Vec<i16> = (0..n).map(|o| s.level(o, Ability::Bond) as i16).collect();
                drop(s);
                if let Some(p) = crate::coop::revive_progress(g, pl) {
                    let ps = crate::coop::real_players(g);
                    let extra = (0..n)
                        .filter(|&o| o != k && lv[o] > 0 && ps[o] != 0 && g.read_i16(ps[o] + LIFE) >= 0 && dist2(g, ps[o], pl) <= 140.0 * 140.0)
                        .map(|o| lv[o])
                        .max()
                        .unwrap_or(0);
                    if extra > 0 && p > 0 {
                        let t = g.read_i16(pl + 0x270);
                        g.write_u16(pl + 0x270, t.saturating_add(extra) as u16);
                    }
                }
            }
            WEP_LIFE_SET => {
                let (w, mode, dmg) = (arg(0) as u32, arg(1) as i32, arg(2) as i32);
                if mode != 0 || dmg >= 0 {
                    return;
                }
                let Some(k) = player_of(g, w) else { return };
                let lv = lock(&self.st).level(k, Ability::Unbreakable);
                if lv > 0 && call.int.len() > 2 {
                    let nd = if lv >= 3 { 0 } else { dmg >> lv };
                    call.int[2] = nd as i64 as u64;
                }
                if lock(&self.st).probe {
                    let nd = call.int.get(2).map_or(dmg, |&v| v as i32);
                    lock(&self.st).log.push(format!("TRIAL probe weapon {w:x} p{} wear {dmg} -> {nd} unbreakable {lv}", k + 1));
                }
            }
            CHEER_CNT_ADD => {
                let cnt = arg(2) as i32;
                let lv = lock(&self.st).top(Ability::CrowdFavourite) as i32;
                if cnt > 0 && lv > 0 && call.int.len() > 2 {
                    call.int[2] = scale(cnt, 100 * (lv + 1)) as i64 as u64;
                }
            }
            HIT_CHECK => {
                // Flaming Blade: the players' weapons (and fists) carry the
                // fire attribute for this frame's hits. Put back in after().
                self.saved_attr.clear();
                let ps = crate::coop::real_players(g);
                let s = lock(&self.st);
                let lv: Vec<u8> = (0..4).map(|k| s.level(k, Ability::FlamingBlade)).collect();
                drop(s);
                for (k, &pl) in ps.iter().enumerate() {
                    if pl == 0 || lv[k] == 0 {
                        continue;
                    }
                    // Every HIT_WORK of the player (fists, kicks) and of
                    // the weapons in hand (classHIT: count, pointer).
                    let mut hits = vec![pl + HIT_WORK_PTR - 4];
                    for o in WEAPONS {
                        let w = g.read_u32(pl + o);
                        if w != 0 {
                            hits.push(w + WEP_HIT);
                        }
                    }
                    let mut works = Vec::new();
                    for (j, h) in hits.into_iter().enumerate() {
                        let (n, base) = (g.read_u32(h).min(16), g.read_u32(h + 4));
                        // The player's HIT_WORK[0] is their body (being hit,
                        // guarding): left alone.
                        let from = if j == 0 { 1 } else { 0 };
                        works.extend((from..n).map(|i| base + i * HIT_WORK_SIZE));
                    }
                    for hw in works.into_iter().filter(|&h| h != 0) {
                        let a = g.read_u64(hw + HW_ATTACK_ATTR);
                        self.saved_attr.push((hw, a));
                        g.write_u64(hw + HW_ATTACK_ATTR, a | ATTR_FIRE);
                    }
                }
            }
            _ => {}
        }
    }

    fn after(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
        if !lock(&self.st).on {
            self.settling.clear();
            self.saved_attr.clear();
            return;
        }
        let g = cx.guest();
        match call.addr {
            THROW_SPD_SET => {
                let (this, obj) = (call.int.first().copied().unwrap_or(0) as u32, call.int.get(1).copied().unwrap_or(0) as u32);
                let id = if obj != 0 { g.read_u8(obj + WEP_ID) } else { 0xff };
                lock(&self.st).log.push(format!("TRIAL throw {this:x} obj {obj:x} id {id} caller {:x}", call.caller));
            }
            0x0016_f040 => {
                let w = call.ret.map_or(0, |r| r.0 as u32);
                lock(&self.st).log.push(format!("TRIAL malloc grp {} id {} -> {w:x} caller {:x}", call.int.get(1).copied().unwrap_or(0), call.int.get(2).copied().unwrap_or(0), call.caller));
            }
            DAMAGE_RESULT => {
                let Some((em, before, by)) = self.settling.pop() else { return };
                let now = g.read_i16(em + LIFE);
                if lock(&self.st).probe && now != before {
                    let b = g.read_i16(em + BURN);
                    lock(&self.st).log.push(format!("TRIAL probe settled {em:x} life {before} -> {now} burn {b}"));
                }
                if before >= 0 && now < 0 {
                    let mut s = lock(&self.st);
                    let k = by.unwrap_or(0);
                    s.kills[k] += 1;
                    let lv = s.level(k, Ability::Bloodthirst) as i32;
                    drop(s);
                    let pl = crate::coop::real_players(g)[k];
                    if lv > 0 && pl != 0 {
                        let max = g.read_i16(pl + LIFE_MAX) as i32;
                        heal(g, pl, (max * 4 * lv / 100).max(1));
                    }
                }
            }
            HIT_CHECK => {
                for (hw, a) in self.saved_attr.drain(..).rev() {
                    g.write_u64(hw + HW_ATTACK_ATTR, a);
                }
            }
            ARROW_SET => {
                if !self.in_arrow {
                    let first = call.ret.map_or(0, |r| r.0 as u32);
                    self.extra_arrows(g, call, first);
                }
            }
            _ => {}
        }
    }
}

/// Installs the Trial's hooks (inert until a run is started). `modes`:
/// the co-op modes' handle (the waves the Trial runs on).
pub fn install(m: &mut crate::Machine, modes: ModeHandle) -> TrialHandle {
    let st: TrialHandle = Arc::new(Mutex::new(TrialState { rerolls: [1; 4], ..Default::default() }));
    m.hooks
        .get_or_insert_with(|| Box::new(crate::hooks::Hooks::new()))
        .add(Box::new(TrialHooks { st: st.clone(), modes, settling: Vec::new(), saved_attr: Vec::new(), in_arrow: false }));
    st
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(players: u8) -> TrialState {
        let mut s = TrialState::default();
        s.start(1234);
        s.players = players;
        s
    }

    #[test]
    fn offers_are_three_different_takeable_abilities() {
        let mut s = run(1);
        s.open();
        let o = s.offers[0];
        assert!(o.iter().all(|&a| a != 0xff));
        assert!(o[0] != o[1] && o[1] != o[2] && o[0] != o[2]);
        // Solo: never Bond; Wildfire only after Flaming Blade.
        for _ in 0..200 {
            s.picks += 1;
            s.open();
            for a in s.offers[0] {
                assert_ne!(a, Ability::Bond as u8);
                assert_ne!(a, Ability::Wildfire as u8);
            }
        }
    }

    #[test]
    fn every_fifth_pick_is_rare() {
        let mut s = run(2);
        s.picks = 4;
        s.open();
        assert!(s.rare);
        for p in 0..2 {
            for a in s.offers[p] {
                assert!(Ability::from_u8(a).unwrap().rare(), "{a}");
            }
        }
    }

    #[test]
    fn picks_level_up_and_close_when_all_chose() {
        let mut s = run(2);
        s.open();
        let a = Ability::from_u8(s.offers[0][1]).unwrap();
        assert!(s.choose(0, 1));
        assert!(!s.choose(0, 2), "one pick each");
        assert!(!s.all_chosen());
        assert!(s.choose(1, 0));
        assert!(s.all_chosen());
        assert_eq!(s.level(0, a), 1);
    }

    #[test]
    fn asks_are_made_once_and_only_for_their_card() {
        let mut s = run(2);
        s.open();
        let before = s.offers[1];
        // The reroll, sent on several frames: one reroll.
        let v = ask::pack(3, ask::REROLL, 0, 1);
        for _ in 0..4 {
            s.asked(1, v);
        }
        assert_eq!((s.rerolls[1], s.cursors[1]), (0, 3));
        assert_ne!(s.offers[1], before);
        // A pick meant for the cards before the reroll does nothing.
        s.asked(1, ask::pack(1, ask::TAKE + 1, 0, 1));
        assert_eq!(s.chosen[1], None);
        s.asked(1, ask::pack(1, ask::TAKE + 1, 0, 0));
        assert_eq!(s.chosen[1], Some(1));
        // Nor does one for another pick's card, or an empty ask.
        s.asked(0, ask::pack(0, ask::TAKE, 1, 1));
        s.asked(0, 0);
        assert_eq!(s.chosen[0], None);
        // A player who is gone does not hold the others up.
        s.asked(0, ask::AWAY);
        assert!(s.all_chosen());
    }

    #[test]
    fn asks_pack_and_unpack() {
        for (c, m, p, r) in [(0, 0, 0, 0), (3, 4, 63, 1), (2, 3, 17, 0), (1, 1, 64 + 5, 1)] {
            let v = ask::pack(c, m, p, r);
            assert_ne!(v, ask::AWAY);
            assert_eq!(ask::unpack(v), Some((c, m, (p & 0x3f) as u8, r)));
        }
        assert_eq!(ask::unpack(0), None);
        assert_eq!(ask::unpack(ask::AWAY), None);
    }

    #[test]
    fn a_joining_player_gets_the_whole_run() {
        let modes: ModeHandle = Default::default();
        let hooks = |s: TrialState| TrialHooks { st: Arc::new(Mutex::new(s)), modes: modes.clone(), settling: Vec::new(), saved_attr: Vec::new(), in_arrow: false };
        let mut s = run(2);
        s.wave = 4;
        s.test_slay = Some(40);
        s.open();
        s.asked(1, ask::pack(2, ask::LOOK, 0, 1));
        s.choose(0, 0);
        assert_eq!(s.pending.len(), 1, "the pick has not changed the game yet");
        let a = hooks(s);
        let mut w = sor_platform::Writer::new();
        a.net_save(&mut w);
        let mut b = hooks(TrialState::default());
        b.net_load(&mut sor_platform::Reader::new(&w.buf)).expect("loads");
        let mut w2 = sor_platform::Writer::new();
        b.net_save(&mut w2);
        assert_eq!(w.buf, w2.buf);
        let (x, y) = (lock(&a.st).clone(), lock(&b.st).clone());
        assert_eq!((x.pending, x.wave, x.cursors, x.offers, x.seed), (y.pending, y.wave, y.cursors, y.offers, y.seed));
    }

    #[test]
    fn reroll_once_a_run() {
        let mut s = run(1);
        s.open();
        assert!(s.reroll(0));
        assert!(!s.reroll(0));
    }

    #[test]
    fn maxed_abilities_are_not_offered() {
        let mut s = run(1);
        for a in Ability::ALL {
            if a != Ability::HeavyHand {
                s.levels[0][a as usize] = a.max_level();
            }
        }
        s.open();
        assert_eq!(s.offers[0], [Ability::HeavyHand as u8, 0xff, 0xff]);
        assert!(s.choose(0, 0));
        assert!(s.all_chosen());
    }

    #[test]
    fn names_parse_back() {
        for a in Ability::ALL {
            assert_eq!(Ability::parse(a.name()), Some(a));
            assert!(!a.blurb(1).is_empty());
        }
        assert_eq!(Ability::parse("triple-shot"), Some(Ability::TripleShot));
    }
}
