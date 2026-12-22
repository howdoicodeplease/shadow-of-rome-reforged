//! Arena mix: variety for the wave modes (Endless Arena, Survive Together,
//! Gladiator's Trial), on top of `coop_modes`' waves.
//!
//! - Places: every few waves the run moves on to another of the game's
//!   real places (its arenas with their own rounds, and story levels whose
//!   fights start on arrival), in a shuffled order (a different mix each
//!   run). The wave count carries over ([`ModeState::carry`]); each place's
//!   own fight is the next wave, and later waves there repeat its fighters.
//! - Weather: a place may get snow or rain, drawn by the game's own snow
//!   and rain effects (the ones its mountain levels use). Snow is deep:
//!   everyone on foot moves slower. Rain makes the footing slippery: the
//!   players skid when they turn or stop.
//! - Modifiers: from wave 2 on, each wave may roll modifiers (more of them
//!   as the waves climb): twice the gladiators, glass bones, gifts from the
//!   stands, brittle steel, burning blades, start at half life.
//!
//! The host fills the place list and the switches (F1); nothing is touched
//! while `on` is false. Movement changes only ever shorten or bend a step
//! the game has already made (never push past where it went), so the
//! game's own collision still holds.
//!
//! [`ModeState::carry`]: crate::coop_modes::ModeState::carry

use std::sync::{Arc, Mutex};

use sor_ps2::Ps2F32;
use sor_sim::guest::Guest;

use crate::coop_modes::{self, ModeHandle};
use crate::hooks::{Call, CallHook, HookCx};
use crate::trial::{
    arena_weapon_ids, scale, slot_of, standing_enemies, weapon_at, AREA_INIT, ATTR_FIRE, DAMAGE_RESULT, HIT_CHECK, HIT_WORK_PTR, HIT_WORK_SIZE,
    HW_ATTACK_ATTR, HW_DAMAGE_RESULT, LIFE, LIFE_MAX, PLAYER_MOVE, PL_LIFE_SET, POS, WEAPONS, WEP_HIT, WEP_LIFE_SET,
};

/// `set_snow(flag)`: the game's snow effect (its mountain levels).
const SET_SNOW: u32 = 0x002b_2070;
/// The effect manager's `entry(this, kind)`: a new effect work (snow is
/// kind 0x1_0014_0003, rain 0x1_0013_0003).
const EFFECT_ENTRY: u32 = 0x001e_adb0;
const EFFECT_MAN: u32 = 0x004e_7490;
const RAIN_KIND: u64 = 0x1_0013_0003;
/// classAREA: +0x65 warp request, +0x66 door, +0x67 scene, +0x68 area.
const AREA: u32 = 0x004e_a0d0;
/// Global: +0xe8 area, +0xfe Area_kind (arena round), +0xfd Area_type.
const GLOBAL: u32 = 0x004b_e200;

/// Frames the field stays empty before the run moves to the next place
/// (before the waves' own WAVE_GAP of 180, after the Trial's picks).
const MOVE_GAP: u32 = 90;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
#[repr(u8)]
pub enum Weather {
    #[default]
    Clear = 0,
    Rain = 1,
    Snow = 2,
}

impl Weather {
    pub fn name(self) -> &'static str {
        match self {
            Weather::Clear => "",
            Weather::Rain => "Rain: slippery footing",
            Weather::Snow => "Deep snow: slower on foot",
        }
    }

    fn from_u8(v: u8) -> Weather {
        match v {
            1 => Weather::Rain,
            2 => Weather::Snow,
            _ => Weather::Clear,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Modifier {
    /// Twice the gladiators this wave.
    Double = 0,
    /// Everyone takes half again as much damage.
    Glass = 1,
    /// The crowd throws weapons in all wave long.
    Gifts = 2,
    /// Weapons wear out three times as fast.
    Brittle = 3,
    /// Every blow sets its target alight.
    Burning = 4,
    /// The wave starts with everyone at half life (at most).
    Frail = 5,
}

pub const MODIFIERS: usize = 6;

impl Modifier {
    pub const ALL: [Modifier; MODIFIERS] = [Modifier::Double, Modifier::Glass, Modifier::Gifts, Modifier::Brittle, Modifier::Burning, Modifier::Frail];

    pub fn name(self) -> &'static str {
        match self {
            Modifier::Double => "Twice the gladiators",
            Modifier::Glass => "Glass bones: all hits hurt more",
            Modifier::Gifts => "Gifts from the stands",
            Modifier::Brittle => "Brittle steel",
            Modifier::Burning => "Burning blades: every blow sets fire",
            Modifier::Frail => "Frail: start the wave at half life",
        }
    }

    pub fn parse(s: &str) -> Option<Modifier> {
        let s = s.trim().to_ascii_lowercase();
        Modifier::ALL.into_iter().find(|m| m.name().to_ascii_lowercase().starts_with(&s))
    }
}

/// The arena wave runs start in (`coop_menu` WAVES_AREA).
pub const START_AREA: u16 = 0x71;

/// The places wave runs move between: the game's arena areas whose own
/// opening fight starts as soon as you walk in (a sweep of every area
/// warped to by door 0: only these placed gladiators on their own; the
/// story levels need their triggers). Each one's opening fight is the
/// first wave there, then the run's waves copy it.
pub const PLACES: [Place; 5] = [
    Place { area: 0x71, door: 0, kind: None, weather: None, name: "The Arena" },
    Place { area: 0x72, door: 0, kind: None, weather: None, name: "The Arena: the statue ground" },
    Place { area: 0x73, door: 0, kind: None, weather: None, name: "The Arena: under the north wall" },
    Place { area: 0x76, door: 0, kind: None, weather: None, name: "The Arena: the siege engines" },
    Place { area: 0x107, door: 0, kind: None, weather: None, name: "The Dark Arena" },
];

/// One place the run can move to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    pub area: u16,
    pub door: u8,
    /// Arena round (`Global.Area_kind`, a STAGE_TBL row): the round's own
    /// fight and set piece. None keeps the current one.
    pub kind: Option<u8>,
    /// Weather the place always has (its own snow), else rolled.
    pub weather: Option<Weather>,
    pub name: &'static str,
}

/// The run as both sides see it.
#[derive(Debug, Clone, Default)]
pub struct MixState {
    /// A wave run is on (the host sets it with the waves).
    pub on: bool,
    /// F1 switches.
    pub places_on: bool,
    pub weather_on: bool,
    pub modifiers_on: bool,
    /// Waves fought in one place before moving on (0 = never move).
    pub every: u32,
    /// Places to visit (the host fills it; shuffled per run).
    pub places: Vec<Place>,
    order: Vec<u8>,
    /// Index into `order` of the place being fought (None: where the run
    /// began).
    pub at: Option<usize>,
    /// Name of the place being fought.
    pub place_name: &'static str,
    pub weather: Weather,
    /// Modifiers of the wave being fought (bits of [`Modifier`]).
    pub mods: u32,
    seed: u64,
    frame: u64,
    /// Waves cleared when the run last moved (or began).
    moved_at: u32,
    /// The wave whose modifiers were rolled.
    rolled: u32,
    quiet: u32,
    /// A warp was asked for and not yet seen through.
    moving: bool,
    /// The weather effect was made in this area.
    fx_made: bool,
    /// Players' last steps (x, z) for skids.
    vel: [[f32; 2]; 4],
    /// Positions before the game's player move, this frame.
    before: [Option<[f32; 2]>; 4],
    gifts: [u32; 4],
    /// Tests: weather from the start; modifiers on every wave.
    pub test_weather: Option<Weather>,
    pub test_mods: u32,
    /// Tests: one enemy falls every N frames.
    pub test_slay: Option<u32>,
    pub log: Vec<String>,
}

impl MixState {
    /// Tests: the SOR_MIX_* switches (see [`from_env`]).
    pub fn test_env(&mut self) {
        self.test_weather = match std::env::var("SOR_MIX_WEATHER").ok().as_deref() {
            Some("rain") => Some(Weather::Rain),
            Some("snow") => Some(Weather::Snow),
            Some("clear") => Some(Weather::Clear),
            _ => self.test_weather,
        };
        for n in std::env::var("SOR_MIX_MODS").unwrap_or_default().split(',').filter(|n| !n.is_empty()) {
            if let Some(md) = Modifier::parse(n) {
                self.test_mods |= 1 << md as u8;
            }
        }
        if let Ok(v) = std::env::var("SOR_MIX_PLACES") {
            self.places = v
                .split(',')
                .filter_map(|p| {
                    let mut it = p.split(':');
                    let area = u16::from_str_radix(it.next()?.trim(), 16).ok()?;
                    let door = it.next().and_then(|d| d.parse().ok()).unwrap_or(0);
                    let kind = it.next().and_then(|k| k.parse().ok());
                    Some(Place { area, door, kind, weather: None, name: PLACES.iter().find(|p| p.area == area).map_or("Test place", |p| p.name) })
                })
                .collect();
        }
        if let Some(n) = std::env::var("SOR_MIX_EVERY").ok().and_then(|v| v.parse().ok()) {
            self.every = n;
        }
        self.test_slay = std::env::var("SOR_MIX_SLAY").ok().and_then(|v| v.parse().ok()).or(self.test_slay);
    }

    /// What the arena throws player `k` (index into its weapon list).
    fn gift(&self, k: usize, weapons: usize) -> usize {
        (self.rand(0x91f7 + k as u64 * 0x1000 + self.frame) % weapons as u64) as usize
    }

    /// A new run (switches and the place list stay).
    pub fn start(&mut self, seed: u64) {
        let keep = (self.places_on, self.weather_on, self.modifiers_on, self.every, std::mem::take(&mut self.places), self.test_weather, self.test_mods, self.test_slay, std::mem::take(&mut self.log));
        *self = MixState { on: true, seed: seed | 1, ..Default::default() };
        (self.places_on, self.weather_on, self.modifiers_on, self.every, self.places, self.test_weather, self.test_mods, self.test_slay, self.log) = keep;
        let mut order: Vec<u8> = (0..self.places.len().min(255) as u8).collect();
        // Fisher-Yates with the run's seed.
        for i in (1..order.len()).rev() {
            let j = (self.rand(0x5eed + i as u64) % (i as u64 + 1)) as usize;
            order.swap(i, j);
        }
        // Runs start in the first arena: not the first move too.
        if order.len() > 1 && self.places[order[0] as usize].area == START_AREA {
            let last = order.len() - 1;
            order.swap(0, last);
        }
        self.order = order;
        if self.places_on {
            self.place_name = self.places.iter().find(|p| p.area == START_AREA).map_or("", |p| p.name);
        }
        if let Some(w) = self.test_weather {
            self.weather = w;
        } else if self.weather_on {
            self.weather = self.roll_weather(0);
        }
    }

    pub fn stop(&mut self) {
        let keep = (self.places_on, self.weather_on, self.modifiers_on, self.every, std::mem::take(&mut self.places), self.test_weather, self.test_mods, self.test_slay, std::mem::take(&mut self.log));
        *self = MixState::default();
        (self.places_on, self.weather_on, self.modifiers_on, self.every, self.places, self.test_weather, self.test_mods, self.test_slay, self.log) = keep;
    }

    fn rand(&self, salt: u64) -> u64 {
        let mut z = self.seed ^ salt.wrapping_mul(0x9e37_79b9_7f4a_7c15);
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// Weather for the n-th place: clear half the time, else rain or snow.
    fn roll_weather(&self, n: u64) -> Weather {
        match self.rand(0x3e47 + n) % 4 {
            0 => Weather::Rain,
            1 => Weather::Snow,
            _ => Weather::Clear,
        }
    }

    /// How many modifiers wave `w` (waves cleared before it) rolls.
    pub fn mod_count(w: u32) -> u32 {
        match w {
            0..=1 => 0,
            2..=5 => 1,
            6..=11 => 2,
            _ => 3,
        }
    }

    /// Modifiers for wave `w` (bits).
    pub fn roll_mods(&self, w: u32) -> u32 {
        let n = MixState::mod_count(w) as usize;
        let mut pool: Vec<u8> = (0..MODIFIERS as u8).collect();
        let mut bits = 0;
        for i in 0..n.min(pool.len()) {
            let j = (self.rand(0x30d5 + w as u64 * 8 + i as u64) % pool.len() as u64) as usize;
            bits |= 1 << pool.remove(j);
        }
        bits
    }

    pub fn has(&self, m: Modifier) -> bool {
        self.mods & 1 << m as u8 != 0
    }

    /// The lines the wave banner shows under the wave: place, weather,
    /// modifiers.
    pub fn banner(&self) -> Vec<String> {
        let mut v = Vec::new();
        if !self.on {
            return v;
        }
        if !self.place_name.is_empty() {
            v.push(self.place_name.to_string());
        }
        if self.weather != Weather::Clear {
            v.push(self.weather.name().to_string());
        }
        for m in Modifier::ALL {
            if self.has(m) {
                v.push(m.name().to_string());
            }
        }
        v
    }

    /// The place the run moves to next (and the order index), if any.
    fn next_place(&self) -> Option<(usize, Place)> {
        if self.order.is_empty() {
            return None;
        }
        let i = self.at.map_or(0, |a| a + 1) % self.order.len();
        Some((i, self.places[self.order[i] as usize]))
    }
}

pub type MixHandle = Arc<Mutex<MixState>>;

pub fn lock(h: &MixHandle) -> std::sync::MutexGuard<'_, MixState> {
    h.lock().unwrap_or_else(|e| e.into_inner())
}

/// Movement factors: (keep of the step, share of the old step kept).
fn footing(w: Weather) -> (f32, f32) {
    match w {
        Weather::Snow => (0.7, 0.0),
        Weather::Rain => (1.0, 0.72),
        Weather::Clear => (1.0, 0.0),
    }
}

struct MixHooks {
    st: MixHandle,
    modes: ModeHandle,
    saved_attr: Vec<(u32, u64)>,
}

impl MixHooks {
    fn frame(&mut self, g: &mut dyn Guest) {
        let (mwave, hold, fight) = {
            let m = coop_modes::lock_pub(&self.modes);
            (m.wave, m.hold, m.fight_started())
        };
        let ps = crate::coop::real_players(g);
        let mut s = lock(&self.st);
        s.frame += 1;
        // Before the game moves the players: where they stand.
        for k in 0..4 {
            let pl = ps[k];
            s.before[k] = (pl != 0).then(|| [g.read_f32(pl + POS).to_f64() as f32, g.read_f32(pl + POS + 8).to_f64() as f32]);
        }
        // The game's own snow/rain effect: only drawn in the levels that
        // load its data (none of the arenas), so the PC renderer draws the
        // weather instead (`sor_render::precip`). SOR_MIX_GAME_FX=1 tries
        // the game's (research).
        if fight && !s.fx_made && s.weather != Weather::Clear && std::env::var_os("SOR_MIX_GAME_FX").is_some() {
            s.fx_made = true;
            let w = s.weather;
            drop(s);
            let made = make_weather(g, w);
            s = lock(&self.st);
            s.log.push(format!("MIX weather {w:?}: effect {made:x}"));
        }
        // A new wave walked in: its modifiers.
        if fight && mwave + 1 != s.rolled {
            s.rolled = mwave + 1;
            let bits = if s.test_mods != 0 { s.test_mods } else if s.modifiers_on { s.roll_mods(mwave) } else { 0 };
            s.mods = bits;
            if bits != 0 {
                let names: Vec<&str> = Modifier::ALL.iter().filter(|&&m| bits & 1 << m as u8 != 0).map(|m| m.name()).collect();
                s.log.push(format!("MIX wave {} modifiers: {}", mwave + 1, names.join(", ")));
            }
            let frail = s.has(Modifier::Frail);
            drop(s);
            if frail {
                for &pl in ps.iter().filter(|&&p| p != 0) {
                    let (l, m) = (g.read_i16(pl + LIFE), g.read_i16(pl + LIFE_MAX));
                    if l > m / 2 {
                        g.write_u16(pl + LIFE, (m / 2) as u16);
                    }
                }
            }
            s = lock(&self.st);
        }
        // Twice the gladiators: the next wave's size.
        let double = s.modifiers_on || s.test_mods != 0;
        let next_double = double && {
            let bits = if s.test_mods != 0 { s.test_mods } else { s.roll_mods(mwave + 1) };
            bits & 1 << Modifier::Double as u8 != 0
        };
        // Gifts from the stands: a weapon thrown in near each player every
        // 8 seconds.
        let mut throws = Vec::new();
        if s.has(Modifier::Gifts) && fight {
            for k in 0..4 {
                if ps[k] == 0 || g.read_i16(ps[k] + LIFE) < 0 {
                    continue;
                }
                if s.gifts[k] == 0 {
                    s.gifts[k] = 8 * 60;
                    throws.push(k);
                }
                s.gifts[k] -= 1;
            }
        }
        // Tests: the game's own scripted kill, one enemy every N frames.
        let slay = s.test_slay.filter(|&n| n > 0 && s.frame % n as u64 == 0).is_some();
        // Moving on: the field empty, the picks (if any) done, enough waves
        // fought here.
        let empty = crate::enemies::alive(g) == 0;
        let mut warp_to = None;
        if s.places_on && s.every > 0 && fight && empty && !hold && !s.moving && mwave + 1 >= s.moved_at + s.every {
            s.quiet += 1;
            if s.quiet >= MOVE_GAP {
                s.quiet = 0;
                warp_to = s.next_place();
            }
        } else {
            s.quiet = 0;
        }
        drop(s);
        coop_modes::lock_pub(&self.modes).size_pct = if next_double { 200 } else { 100 };
        for k in throws {
            let ids = arena_weapon_ids(g);
            if ids.is_empty() {
                break;
            }
            let pick = ids[lock(&self.st).gift(k, ids.len())];
            let w = weapon_at(g, ps[k], pick, 70.0, true);
            lock(&self.st).log.push(format!("MIX p{} gift: weapon id {pick} -> {w:x}", k + 1));
        }
        if slay {
            if let Some(&e) = standing_enemies(g).first() {
                g.call(0x0024_8e50, &[e as u64], &[]);
            }
        }
        if let Some((i, p)) = warp_to {
            // The wave just cleared counts; the next place's own fight is
            // the next wave.
            if g.read_u8(AREA + 0x65) == 0 {
                let mut m = coop_modes::lock_pub(&self.modes);
                m.carry = true;
                m.wave += 1;
                m.hold = false;
                let w = m.wave;
                drop(m);
                if let Some(k) = p.kind {
                    g.write_u8(GLOBAL + 0xfe, k);
                }
                g.write_u8(AREA + 0x66, p.door);
                g.write_u8(AREA + 0x67, 0xff);
                g.write_u16(AREA + 0x68, p.area);
                g.write_u8(AREA + 0x65, 1);
                let mut s = lock(&self.st);
                s.moving = true;
                s.at = Some(i);
                s.moved_at = w;
                s.place_name = p.name;
                let n = i as u64 + 1;
                s.weather = s.test_weather.or(p.weather).unwrap_or_else(|| if s.weather_on { s.roll_weather(n) } else { Weather::Clear });
                let wt = s.weather;
                s.log.push(format!("MIX move to {} (area {:03x} door {} kind {:?}) after wave {w}, weather {wt:?}", p.name, p.area, p.door, p.kind));
            }
        }
    }

    /// After the game moved the players: snow shortens their steps, rain
    /// lets them skid (the step bends toward the last one).
    fn footing(&mut self, g: &mut dyn Guest) {
        let ps = crate::coop::real_players(g);
        let mut s = lock(&self.st);
        let (keep, carry) = footing(s.weather);
        if keep == 1.0 && carry == 0.0 {
            return;
        }
        for k in 0..4 {
            let (pl, Some(b)) = (ps[k], s.before[k]) else { continue };
            if pl == 0 || g.read_i16(pl + LIFE) < 0 {
                s.vel[k] = [0.0; 2];
                continue;
            }
            let (x, z) = (g.read_f32(pl + POS).to_f64() as f32, g.read_f32(pl + POS + 8).to_f64() as f32);
            let d = [x - b[0], z - b[1]];
            let len = (d[0] * d[0] + d[1] * d[1]).sqrt();
            // A warp or a throw: no skid.
            if len > 40.0 {
                s.vel[k] = [0.0; 2];
                continue;
            }
            let v = s.vel[k];
            let mut out = [d[0] * keep * (1.0 - carry) + v[0] * carry, d[1] * keep * (1.0 - carry) + v[1] * carry];
            // Never further than the game's own step or the last skid
            // (fading): the game's collision still holds.
            let vl = (v[0] * v[0] + v[1] * v[1]).sqrt();
            let cap = (len * keep).max(vl * 0.9);
            let ol = (out[0] * out[0] + out[1] * out[1]).sqrt();
            if ol > cap && ol > 0.0 {
                out = [out[0] * cap / ol, out[1] * cap / ol];
            }
            if ol < 0.05 {
                out = [0.0; 2];
            }
            s.vel[k] = out;
            if (out[0] - d[0]).abs() > 1e-4 || (out[1] - d[1]).abs() > 1e-4 {
                g.write_f32(pl + POS, Ps2F32::from_f32_bits(b[0] + out[0]));
                g.write_f32(pl + POS + 8, Ps2F32::from_f32_bits(b[1] + out[1]));
            }
        }
    }
}

/// The game's snow or rain effect, as its levels make them.
fn make_weather(g: &mut dyn Guest, w: Weather) -> u32 {
    match w {
        Weather::Snow => g.call(SET_SNOW, &[0], &[]).0 as u32,
        Weather::Rain => {
            let e = g.call(EFFECT_ENTRY, &[EFFECT_MAN as u64, RAIN_KIND], &[]).0 as u32;
            if e != 0 {
                // As set_snow sets up its work: drawn, no stop.
                let f = g.read_u16(e + 0x10);
                g.write_u16(e + 0x10, f | 33);
                g.write_u32(e + 0x20, 0x5f4f_4f4f);
                g.write_u8(e + 0x13, 0);
                g.write_u32(e + 0x24, 0);
                g.write_u8(e + 0x2c, 0);
                g.write_u8(e + 0x12, 0);
                g.write_u32(e + 0x90, 0);
                g.write_u8(e + 0x94, 0);
            }
            e
        }
        Weather::Clear => 0,
    }
}

impl CallHook for MixHooks {
    fn name(&self) -> &str {
        "arena-mix"
    }

    fn net_save(&self, w: &mut sor_platform::Writer) -> bool {
        let s = lock(&self.st);
        w.bool(s.on);
        w.u8(s.weather as u8);
        w.u32(s.mods);
        w.u64(s.seed);
        w.u64(s.frame);
        w.u32(s.moved_at);
        w.u32(s.rolled);
        w.u32(s.quiet);
        w.bool(s.moving);
        w.bool(s.fx_made);
        w.u32(s.at.map_or(u32::MAX, |a| a as u32));
        for v in s.vel {
            w.u32(v[0].to_bits());
            w.u32(v[1].to_bits());
        }
        for v in s.gifts {
            w.u32(v);
        }
        // The host's switches and its list of places, in its order.
        w.bool(s.places_on);
        w.bool(s.weather_on);
        w.bool(s.modifiers_on);
        w.u32(s.every);
        w.len(s.places.len());
        for p in &s.places {
            w.u16(p.area);
            w.u8(p.door);
            w.u8(p.kind.unwrap_or(0xff));
            w.u8(p.weather.map_or(0xff, |v| v as u8));
        }
        w.len(s.order.len());
        for &i in &s.order {
            w.u8(i);
        }
        w.u16(PLACES.iter().find(|p| p.name == s.place_name).map_or(0, |p| p.area));
        w.u8(s.test_weather.map_or(0xff, |v| v as u8));
        w.u32(s.test_mods);
        w.u32(s.test_slay.unwrap_or(0));
        true
    }

    fn net_load(&mut self, r: &mut sor_platform::Reader<'_>) -> Result<(), sor_platform::SnapError> {
        let mut s = lock(&self.st);
        s.on = r.bool()?;
        s.weather = Weather::from_u8(r.u8()?);
        s.mods = r.u32()?;
        s.seed = r.u64()?;
        s.frame = r.u64()?;
        s.moved_at = r.u32()?;
        s.rolled = r.u32()?;
        s.quiet = r.u32()?;
        s.moving = r.bool()?;
        s.fx_made = r.bool()?;
        s.at = match r.u32()? {
            u32::MAX => None,
            v => Some(v as usize),
        };
        for k in 0..4 {
            s.vel[k] = [f32::from_bits(r.u32()?), f32::from_bits(r.u32()?)];
        }
        for k in 0..4 {
            s.gifts[k] = r.u32()?;
        }
        s.places_on = r.bool()?;
        s.weather_on = r.bool()?;
        s.modifiers_on = r.bool()?;
        s.every = r.u32()?;
        let name = |area: u16| PLACES.iter().find(|p| p.area == area).map_or("", |p| p.name);
        s.places.clear();
        for _ in 0..r.len(256)? {
            let (area, door, kind, weather) = (r.u16()?, r.u8()?, r.u8()?, r.u8()?);
            s.places.push(Place { area, door, kind: (kind != 0xff).then_some(kind), weather: (weather != 0xff).then(|| Weather::from_u8(weather)), name: name(area) });
        }
        s.order.clear();
        for _ in 0..r.len(256)? {
            let i = r.u8()?;
            if (i as usize) < s.places.len() {
                s.order.push(i);
            }
        }
        s.place_name = name(r.u16()?);
        s.test_weather = Some(r.u8()?).filter(|&v| v != 0xff).map(Weather::from_u8);
        s.test_mods = r.u32()?;
        s.test_slay = Some(r.u32()?).filter(|&v| v != 0);
        Ok(())
    }

    fn rewind_save(&self) -> Option<Box<dyn std::any::Any + Send>> {
        let mut s = lock(&self.st).clone();
        s.log = Vec::new();
        Some(Box::new(s))
    }

    fn rewind_load(&mut self, state: &(dyn std::any::Any + Send)) {
        if let Some(s) = state.downcast_ref::<MixState>() {
            let mut st = lock(&self.st);
            let log = std::mem::take(&mut st.log);
            *st = MixState { log, ..s.clone() };
        }
    }

    fn addrs(&self) -> Vec<u32> {
        vec![PLAYER_MOVE, AREA_INIT, DAMAGE_RESULT, PL_LIFE_SET, WEP_LIFE_SET, HIT_CHECK]
    }

    fn before(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
        if !lock(&self.st).on {
            return;
        }
        let arg = |i: usize| call.int.get(i).copied().unwrap_or(0);
        let g = cx.guest();
        match call.addr {
            PLAYER_MOVE => self.frame(g),
            AREA_INIT => {
                let mut s = lock(&self.st);
                s.fx_made = false;
                s.moving = false;
                s.vel = [[0.0; 2]; 4];
                s.quiet = 0;
            }
            DAMAGE_RESULT => {
                // Glass bones: the enemies' side.
                if !lock(&self.st).has(Modifier::Glass) {
                    return;
                }
                let em = arg(0) as u32;
                let hw = g.read_u32(em + HIT_WORK_PTR);
                if hw != 0 {
                    let d = g.read_u16(hw + HW_DAMAGE_RESULT) as i32;
                    g.write_u16(hw + HW_DAMAGE_RESULT, scale(d, 150).min(u16::MAX as i32) as u16);
                }
            }
            PL_LIFE_SET => {
                // Glass bones: the players' side.
                let (pl, life, flag) = (arg(0) as u32, arg(1) as i32, arg(2) as i32);
                if life >= 0 || flag < 0 || !lock(&self.st).has(Modifier::Glass) || slot_of(g, pl).is_none() {
                    return;
                }
                if call.int.len() > 1 {
                    call.int[1] = scale(life, 150) as i64 as u64;
                }
            }
            WEP_LIFE_SET => {
                // Brittle steel: weapon wear three times over.
                let (mode, dmg) = (arg(1) as i32, arg(2) as i32);
                if mode != 0 || dmg >= 0 || !lock(&self.st).has(Modifier::Brittle) {
                    return;
                }
                if call.int.len() > 2 {
                    call.int[2] = (dmg * 3) as i64 as u64;
                }
            }
            HIT_CHECK => {
                // Burning blades: every attack of everyone on the field
                // carries fire for this frame's hits (put back in after()).
                self.saved_attr.clear();
                if !lock(&self.st).has(Modifier::Burning) {
                    return;
                }
                let mut chars: Vec<u32> = crate::coop::real_players(g).into_iter().filter(|&p| p != 0).collect();
                chars.extend(standing_enemies(g));
                for c in chars {
                    let mut hits = vec![c + HIT_WORK_PTR - 4];
                    for o in WEAPONS {
                        let w = g.read_u32(c + o);
                        if w != 0 && w < 0x0200_0000 {
                            hits.push(w + WEP_HIT);
                        }
                    }
                    for (j, h) in hits.into_iter().enumerate() {
                        let (n, base) = (g.read_u32(h).min(16), g.read_u32(h + 4));
                        if base == 0 {
                            continue;
                        }
                        // HIT_WORK[0] of a character is its body.
                        for i in (if j == 0 { 1 } else { 0 })..n {
                            let hw = base + i * HIT_WORK_SIZE;
                            let a = g.read_u64(hw + HW_ATTACK_ATTR);
                            self.saved_attr.push((hw, a));
                            g.write_u64(hw + HW_ATTACK_ATTR, a | ATTR_FIRE);
                        }
                    }
                }
            }
            _ => {}
        }
    }

    fn after(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
        let g = cx.guest();
        match call.addr {
            HIT_CHECK => {
                for (hw, a) in self.saved_attr.drain(..).rev() {
                    g.write_u64(hw + HW_ATTACK_ATTR, a);
                }
            }
            PLAYER_MOVE if lock(&self.st).on => self.footing(g),
            _ => {}
        }
    }
}

pub fn install(m: &mut crate::Machine, modes: ModeHandle) -> MixHandle {
    let st: MixHandle = Arc::new(Mutex::new(MixState { every: 3, places_on: true, weather_on: true, modifiers_on: true, ..Default::default() }));
    m.hooks.get_or_insert_with(|| Box::new(crate::hooks::Hooks::new())).add(Box::new(MixHooks { st: st.clone(), modes, saved_attr: Vec::new() }));
    st
}

/// Headless tests: SOR_MIX=SEED starts a run (with the waves), and
/// SOR_MIX_WEATHER=rain|snow, SOR_MIX_MODS="Twice,Glass" (name starts),
/// SOR_MIX_PLACES="072,075:0:1" (AREA[:DOOR[:KIND]] hex area),
/// SOR_MIX_EVERY=N, SOR_MIX_SLAY=N set it up.
pub fn from_env(m: &mut crate::Machine, modes: ModeHandle) -> Option<MixHandle> {
    let seed: u64 = std::env::var("SOR_MIX").ok()?.parse().unwrap_or(1);
    let h = install(m, modes);
    let mut s = lock(&h);
    s.test_env();
    s.start(seed);
    drop(s);
    Some(h)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modifiers_grow_with_the_waves() {
        let mut s = MixState::default();
        s.start(77);
        assert_eq!(s.roll_mods(0), 0);
        assert_eq!(s.roll_mods(1), 0);
        assert_eq!(s.roll_mods(3).count_ones(), 1);
        assert_eq!(s.roll_mods(8).count_ones(), 2);
        assert_eq!(s.roll_mods(20).count_ones(), 3);
        // The same run rolls the same modifiers.
        assert_eq!(s.roll_mods(9), s.roll_mods(9));
    }

    #[test]
    fn places_are_shuffled_and_all_visited() {
        let mut s = MixState::default();
        s.places = (0..6).map(|i| Place { area: 0x70 + i, door: 0, kind: None, weather: None, name: "x" }).collect();
        s.start(5);
        let mut seen = Vec::new();
        for _ in 0..6 {
            let (i, p) = s.next_place().unwrap();
            seen.push(p.area);
            s.at = Some(i);
        }
        seen.sort();
        assert_eq!(seen, (0..6).map(|i| 0x70 + i).collect::<Vec<_>>());
        let mut t = MixState { places: s.places.clone(), ..Default::default() };
        t.start(6);
        assert_ne!(s.order, t.order, "a different mix each run");
    }

    #[test]
    fn a_joining_player_goes_to_the_same_places() {
        let modes: ModeHandle = Default::default();
        let hooks = |s: MixState| MixHooks { st: Arc::new(Mutex::new(s)), modes: modes.clone(), saved_attr: Vec::new() };
        let mut s = MixState { places_on: true, weather_on: true, modifiers_on: false, every: 3, places: PLACES.to_vec(), ..Default::default() };
        s.start(99);
        let a = hooks(s);
        let mut w = sor_platform::Writer::new();
        a.net_save(&mut w);
        // The other PC has its own switches and no list yet.
        let mut b = hooks(MixState { places_on: false, modifiers_on: true, every: 7, ..Default::default() });
        b.net_load(&mut sor_platform::Reader::new(&w.buf)).expect("loads");
        let (x, y) = (lock(&a.st).clone(), lock(&b.st).clone());
        assert_eq!(x.next_place(), y.next_place());
        assert_eq!((x.places, x.order, x.place_name, x.weather), (y.places, y.order, y.place_name, y.weather));
        assert_eq!((y.places_on, y.weather_on, y.modifiers_on, y.every), (true, true, false, 3));
        assert_eq!((x.seed, x.moved_at), (y.seed, y.moved_at));
    }

    #[test]
    fn names_parse() {
        for m in Modifier::ALL {
            assert_eq!(Modifier::parse(&m.name()[..6]), Some(m));
        }
    }
}
