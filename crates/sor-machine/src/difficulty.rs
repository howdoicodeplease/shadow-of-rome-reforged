//! PC difficulty levels: Story, Nightmare, Insane, Shadow of Rome and
//! Custom on top of the game's own Easy, Normal, Hard and Extreme.
//!
//! # How the game does difficulty
//!
//! One byte, `DAT_004be304` (`classGLOBAL::Difficulty`), holds the level:
//! 0 Normal, 1 Hard, 2 Extreme, 3 Easy. It indexes about twenty small
//! tables in `.data` (damage the player takes `0x4b1a88`, damage enemies
//! take `0x4b1ab4`, stun and down times `0x4b1a90` / `0x4b1ab8` /
//! `0x4b1abc`, weapon durability `0x4b1ac0`, the salvo chain window
//! `0x4b1ac8`, food `0x4b1a98`...), picks per-level enemy life tables
//! (`EM_PARAM_TBL::mpLife_tbl`), enemy placement files, crowd rank tables,
//! and enemy AI scripts read it through `Em_parameter_read` (id 84). The
//! title's difficulty select (`classTITLE_TASK::move_main`, mRno2 5) offers
//! the ids in `mDifficulty_id` (+0x2f) and writes the chosen one to the
//! byte; the save keeps it (`classSAVEDATA::mDifficulty`).
//!
//! # How the PC levels work
//!
//! The byte stays one of the game's own four values (its *base*), so every
//! table lookup stays in range and the original levels are untouched. A PC
//! level adds a [`Tuning`] on top, applied by call hooks (see [`hooks`]):
//!
//! | Setting | Hook |
//! | --- | --- |
//! | Damage taken | `Pl_life_set` (0x159420): negative life changes |
//! | Damage dealt, enemy health | `classCHARACTER::com_damage_life_set` (0x1b8bc0): damage to non-players, times dealt / health |
//! | Enemy AI | `Em_parameter_read` (0x235860) id 84: the level the AI scripts see |
//! | Crowd | `classAUDIENCE::cheer_cnt_add` (0x1fc6a0): positive cheer counts |
//! | Weapon durability | `classWEAPON::weapon_init` (0x1a6860): `mLife_max` of weapons the game scales by level |
//! | Food healing | `Pl_life_set` gains made inside `Com_attack_use_food` (0x1dd610) |
//! | Enemy numbers | `classENEMY_MAN::character_set` (0x1d68f0): extra copies, see [`crate::enemies`] |
//!
//! The level and its tuning live in guest RAM, in the last 32 bytes of
//! `classSAVEDATA::reserve` (see [`BLOCK`]): unused by the game, copied
//! whole into and out of the memory-card save, the continue copy and
//! snapshots. So a save keeps its PC level and its Custom values, a loaded
//! snapshot plays on with the same tuning, and every hook reads its numbers
//! from the game's own memory (a run is as deterministic as before). With
//! no block (every original level, every old save) no hook changes
//! anything: the original levels play bit for bit as before.
//!
//! Mods can read the block too, and their own hooks on the same addresses
//! run after these (hooks run in the order added).
//!
//! [`hooks`]: crate::hooks

use std::sync::{Arc, Mutex};

use sor_ps2::Ps2F32;

use crate::hooks::{Call, CallHook, HookCx};

/// `DAT_004be304`: the game's difficulty byte.
pub const GAME_LEVEL: u32 = 0x004b_e304;
/// The live `classSAVEDATA`.
pub const SAVEDATA: u32 = 0x0055_1c00;
/// The PC block: `classSAVEDATA::reserve` (+0xcc8, 616 bytes) ends at
/// +0xf30; the block is its last 32 bytes.
pub const BLOCK: u32 = SAVEDATA + 0xf10;
pub const BLOCK_LEN: u32 = 32;
/// "PCDF", little-endian, at the block's start.
pub const MAGIC: u32 = u32::from_le_bytes(*b"PCDF");

// The game's level ids.
pub const NORMAL: u8 = 0;
pub const HARD: u8 = 1;
pub const EXTREME: u8 = 2;
pub const EASY: u8 = 3;

// Hooked functions.
const PL_LIFE_SET: u32 = 0x0015_9420;
const COM_DAMAGE_LIFE_SET: u32 = 0x001b_8bc0;
const EM_PARAMETER_READ: u32 = 0x0023_5860;
const CHEER_CNT_ADD: u32 = 0x001f_c6a0;
const WEAPON_INIT: u32 = 0x001a_6860;
const USE_FOOD: u32 = 0x001d_d610;
/// `classSAVEDATA::reset`: clears the save image (the block with it) when
/// a game starts, after the difficulty was chosen.
const SAVEDATA_RESET: u32 = 0x002f_22d0;
/// `classTITLE_TASK::move_main`: the difficulty select.
pub const TITLE_MAIN: u32 = 0x0013_e950;
/// `classTITLE_TASK::title_trans`: draws the title menus (type 3 is the
/// difficulty list).
pub const TITLE_TRANS: u32 = 0x0013_da70;
/// `classANM_SPR` sprite draw: in the difficulty list, sprite 7 is the
/// "Select a Difficulty Level:" heading and 8 to 11 the level names.
const SPR_DRAW: u32 = 0x0033_4c00;

/// `Em_parameter_read` id that answers the difficulty.
const PARAM_DIFFICULTY: i32 = 84;

/// The levels offered, in menu order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Level {
    Story,
    Easy,
    Normal,
    Hard,
    Extreme,
    Nightmare,
    Insane,
    Custom,
    /// The hardest: Insane, with more enemies in every fight.
    ShadowOfRome,
}

impl Level {
    /// Menu order. Codes in the save block are positions here, so new
    /// levels go at the end.
    pub const ALL: [Level; 9] = [
        Level::Story,
        Level::Easy,
        Level::Normal,
        Level::Hard,
        Level::Extreme,
        Level::Nightmare,
        Level::Insane,
        Level::Custom,
        Level::ShadowOfRome,
    ];

    /// Menu order: the PC's hardest sits under Insane, Custom last.
    pub const MENU: [Level; 9] = [
        Level::Story,
        Level::Easy,
        Level::Normal,
        Level::Hard,
        Level::Extreme,
        Level::Nightmare,
        Level::Insane,
        Level::ShadowOfRome,
        Level::Custom,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Level::Story => "Story",
            Level::Easy => "Easy",
            Level::Normal => "Normal",
            Level::Hard => "Hard",
            Level::Extreme => "Extreme",
            Level::Nightmare => "Nightmare",
            Level::Insane => "Insane",
            Level::Custom => "Custom",
            Level::ShadowOfRome => "Shadow of Rome",
        }
    }

    /// Case, spaces, dashes and underscores ignored ("shadow-of-rome").
    pub fn parse(s: &str) -> Option<Level> {
        let key = |s: &str| s.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>().to_ascii_lowercase();
        let s = key(s);
        Level::ALL.into_iter().find(|l| key(l.name()) == s)
    }

    /// The code kept in the block.
    pub fn code(self) -> u8 {
        Level::ALL.iter().position(|&l| l == self).unwrap_or(0) as u8 + 1
    }

    pub fn from_code(c: u8) -> Option<Level> {
        Level::ALL.get((c as usize).checked_sub(1)?).copied()
    }

    /// The game's own level, for Easy, Normal, Hard and Extreme.
    pub fn original(self) -> Option<u8> {
        match self {
            Level::Easy => Some(EASY),
            Level::Normal => Some(NORMAL),
            Level::Hard => Some(HARD),
            Level::Extreme => Some(EXTREME),
            _ => None,
        }
    }

    /// The tuning a PC level plays with (`custom` for Custom); `None` for
    /// the game's own levels.
    pub fn tuning(self, custom: &Tuning) -> Option<Tuning> {
        Some(match self {
            Level::Story => Tuning::STORY,
            Level::Nightmare => Tuning::NIGHTMARE,
            Level::Insane => Tuning::INSANE,
            Level::ShadowOfRome => Tuning::SHADOW_OF_ROME,
            Level::Custom => *custom,
            _ => return None,
        })
    }

    /// One line for the menu.
    pub fn blurb(self) -> &'static str {
        match self {
            Level::Story => "For the story: enemies hit softly and fall fast, the crowd loves you.",
            Level::Easy => "The game's own Easy.",
            Level::Normal => "The game as it was meant to be played.",
            Level::Hard => "The game's own Hard.",
            Level::Extreme => "The game's own Extreme.",
            Level::Nightmare => "Hard, with tougher, smarter enemies who hit harder, and a colder crowd.",
            Level::Insane => "Nightmare and worse: every blow can be your last.",
            Level::Custom => "Your own rules, set in PC Settings > General > Custom difficulty (F1).",
            Level::ShadowOfRome => "Insane, and twice the enemies in every fight. Only for true gladiators.",
        }
    }
}

/// A PC level's settings. Percentages are of the base level's own values
/// (100 = as the base level).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tuning {
    /// The game level whose tables, enemy placements and records are used.
    pub base: u8,
    /// The level the enemy AI scripts are told.
    pub ai: u8,
    /// Damage the player takes.
    pub taken: u16,
    /// Damage enemies take.
    pub dealt: u16,
    /// Enemy health (damage to enemies is divided by it).
    pub health: u16,
    /// Crowd (salvo) gauge gain.
    pub crowd: u16,
    /// Durability of weapons.
    pub weapons: u16,
    /// Life restored by food.
    pub healing: u16,
    /// Enemies in a fight, in percent of the game's
    /// ([`ENEMIES_MIN`](Self::ENEMIES_MIN)..[`ENEMIES_MAX`](Self::ENEMIES_MAX));
    /// see [`crate::enemies`].
    pub enemies: u16,
}

impl Default for Tuning {
    fn default() -> Self {
        Tuning { base: NORMAL, ai: NORMAL, taken: 100, dealt: 100, health: 100, crowd: 100, weapons: 100, healing: 100, enemies: 100 }
    }
}

impl Tuning {
    pub const STORY: Tuning =
        Tuning { base: EASY, ai: EASY, taken: 40, dealt: 150, health: 75, crowd: 150, weapons: 200, healing: 200, enemies: 100 };
    pub const NIGHTMARE: Tuning =
        Tuning { base: HARD, ai: EXTREME, taken: 150, dealt: 85, health: 130, crowd: 80, weapons: 80, healing: 75, enemies: 100 };
    pub const INSANE: Tuning =
        Tuning { base: HARD, ai: EXTREME, taken: 220, dealt: 70, health: 160, crowd: 65, weapons: 60, healing: 50, enemies: 100 };
    pub const SHADOW_OF_ROME: Tuning = Tuning { enemies: 200, ..Tuning::INSANE };

    /// Limits for the enemy numbers (percent).
    pub const ENEMIES_MIN: u16 = crate::enemies::Scale::MIN_PERCENT;
    pub const ENEMIES_MAX: u16 = crate::enemies::Scale::MAX_PERCENT;

    /// Percent limits for the sliders.
    pub const MIN: u16 = 10;
    pub const MAX: u16 = 500;

    fn clamp(mut self) -> Tuning {
        for v in [
            &mut self.taken,
            &mut self.dealt,
            &mut self.health,
            &mut self.crowd,
            &mut self.weapons,
            &mut self.healing,
        ] {
            *v = (*v).clamp(Self::MIN, Self::MAX);
        }
        self.enemies = self.enemies.clamp(Self::ENEMIES_MIN, Self::ENEMIES_MAX);
        if self.base > 3 {
            self.base = NORMAL;
        }
        if self.ai > 3 {
            self.ai = self.base;
        }
        self
    }

    /// Reads `difficulty.ini`'s `[custom]` keys (unknown keys ignored).
    pub fn parse_ini(text: &str) -> (Tuning, bool) {
        let mut t = Tuning::default();
        let mut extra = true;
        for line in text.lines() {
            let line = line.split(['#', ';']).next().unwrap_or("").trim();
            let Some((k, v)) = line.split_once('=') else { continue };
            let (k, v) = (k.trim().to_ascii_lowercase(), v.trim());
            let pct = v.trim_end_matches('%').trim().parse::<u16>().ok();
            match k.as_str() {
                "extra_levels" => extra = !matches!(v.to_ascii_lowercase().as_str(), "off" | "false" | "0" | "no"),
                "base" => t.base = level_id(v).unwrap_or(t.base),
                "enemy_ai" => t.ai = level_id(v).unwrap_or(t.ai),
                "damage_taken" => t.taken = pct.unwrap_or(t.taken),
                "damage_dealt" => t.dealt = pct.unwrap_or(t.dealt),
                "enemy_health" => t.health = pct.unwrap_or(t.health),
                "crowd" => t.crowd = pct.unwrap_or(t.crowd),
                "weapon_durability" => t.weapons = pct.unwrap_or(t.weapons),
                "food_healing" => t.healing = pct.unwrap_or(t.healing),
                "enemy_numbers" => t.enemies = pct.unwrap_or(t.enemies),
                _ => {}
            }
        }
        (t.clamp(), extra)
    }

    pub fn to_ini(&self, extra: bool) -> String {
        format!(
            "# Shadow of Rome Reforged: difficulty\n\
             # extra_levels: on shows Story, Nightmare, Insane, Shadow of Rome and\n\
             # Custom in the game's difficulty select; off shows only the game's\n\
             # own levels.\n\
             extra_levels = {}\n\
             \n\
             # The Custom level. base: the game level it builds on (Easy, Normal,\n\
             # Hard, Extreme); enemy_ai: how the enemies think; the rest are\n\
             # percentages of the base level ({}..{}); enemy_numbers: enemies per\n\
             # fight in percent of the game's ({}..{}).\n\
             [custom]\n\
             base = {}\n\
             enemy_ai = {}\n\
             damage_taken = {}\n\
             damage_dealt = {}\n\
             enemy_health = {}\n\
             crowd = {}\n\
             weapon_durability = {}\n\
             food_healing = {}\n\
             enemy_numbers = {}\n",
            if extra { "on" } else { "off" },
            Self::MIN,
            Self::MAX,
            Self::ENEMIES_MIN,
            Self::ENEMIES_MAX,
            level_name(self.base),
            level_name(self.ai),
            self.taken,
            self.dealt,
            self.health,
            self.crowd,
            self.weapons,
            self.healing,
            self.enemies
        )
    }
}

/// Name of a game level id.
pub fn level_name(id: u8) -> &'static str {
    match id {
        NORMAL => "Normal",
        HARD => "Hard",
        EXTREME => "Extreme",
        EASY => "Easy",
        _ => "?",
    }
}

fn level_id(s: &str) -> Option<u8> {
    match s.trim().to_ascii_lowercase().as_str() {
        "easy" => Some(EASY),
        "normal" => Some(NORMAL),
        "hard" => Some(HARD),
        "extreme" | "very hard" => Some(EXTREME),
        _ => None,
    }
}

/// The game levels in their menu order (easiest first).
pub const GAME_ORDER: [u8; 4] = [EASY, NORMAL, HARD, EXTREME];

// ---------------------------------------------------------------------
// The block in guest RAM.

/// Minimal guest memory access, so the block can be read both from a hook
/// (through [`sor_sim::guest::Guest`]) and from the host between frames.
pub trait Bytes {
    fn rd8(&mut self, a: u32) -> u8;
    fn wr8(&mut self, a: u32, v: u8);
}

impl Bytes for dyn sor_sim::guest::Guest + '_ {
    fn rd8(&mut self, a: u32) -> u8 {
        self.read_u8(a)
    }
    fn wr8(&mut self, a: u32, v: u8) {
        self.write_u8(a, v)
    }
}

impl Bytes for crate::Machine {
    fn rd8(&mut self, a: u32) -> u8 {
        self.ram.rd(a)
    }
    fn wr8(&mut self, a: u32, v: u8) {
        self.ram.wr(a, v)
    }
}

/// What the block holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Active {
    pub level: Level,
    pub tuning: Tuning,
}

/// Reads the PC level from guest RAM: `None` when there is none (an
/// original level), or when the game's byte no longer matches the block's
/// base (the block is then stale and ignored).
pub fn read_active(m: &mut (impl Bytes + ?Sized)) -> Option<Active> {
    let mut b = [0u8; 22];
    for (i, x) in b.iter_mut().enumerate() {
        *x = m.rd8(BLOCK + i as u32);
    }
    if u32::from_le_bytes([b[0], b[1], b[2], b[3]]) != MAGIC || b[4] != 1 {
        return None;
    }
    let level = Level::from_code(b[5])?;
    let h = |i: usize| u16::from_le_bytes([b[i], b[i + 1]]);
    let tuning = Tuning {
        base: b[6],
        ai: b[7],
        taken: h(8),
        dealt: h(10),
        health: h(12),
        crowd: h(14),
        weapons: h(16),
        healing: h(18),
        // Blocks written before enemy numbers existed hold 0 here.
        enemies: if h(20) == 0 { 100 } else { h(20) },
    }
    .clamp();
    if m.rd8(GAME_LEVEL) != tuning.base {
        return None;
    }
    Some(Active { level, tuning })
}

/// Writes the block (`None` clears it, writing only if it is set, so an
/// original level leaves memory exactly as the game made it).
pub fn write_active(m: &mut (impl Bytes + ?Sized), a: Option<Active>) {
    match a {
        None => {
            let set = (0..4).any(|i| m.rd8(BLOCK + i) != 0);
            if set {
                for i in 0..BLOCK_LEN {
                    m.wr8(BLOCK + i, 0);
                }
            }
        }
        Some(Active { level, tuning: t }) => {
            let t = t.clamp();
            let mut b = [0u8; BLOCK_LEN as usize];
            b[..4].copy_from_slice(&MAGIC.to_le_bytes());
            b[4] = 1;
            b[5] = level.code();
            b[6] = t.base;
            b[7] = t.ai;
            for (i, v) in [t.taken, t.dealt, t.health, t.crowd, t.weapons, t.healing, t.enemies].into_iter().enumerate() {
                b[8 + 2 * i..10 + 2 * i].copy_from_slice(&v.to_le_bytes());
            }
            for (i, &x) in b.iter().enumerate() {
                m.wr8(BLOCK + i as u32, x);
            }
        }
    }
}

/// The level a run is playing: the PC level, or the game's own from its
/// byte (`None` outside a game, when the byte is out of range).
pub fn current(m: &mut (impl Bytes + ?Sized)) -> Option<Level> {
    if let Some(a) = read_active(m) {
        return Some(a.level);
    }
    match m.rd8(GAME_LEVEL) {
        EASY => Some(Level::Easy),
        NORMAL => Some(Level::Normal),
        HARD => Some(Level::Hard),
        EXTREME => Some(Level::Extreme),
        _ => None,
    }
}

// ---------------------------------------------------------------------
// Shared between the hooks and the host.

/// What the host (menu, settings) and the hooks share.
#[derive(Debug, Clone)]
pub struct Shared {
    /// Offer the PC levels in the game's difficulty select.
    pub extra_levels: bool,
    /// The host draws the difficulty list itself (the game's own list is
    /// then not drawn).
    pub overlay: bool,
    /// The level highlighted in the host's list, while it is up.
    pub highlight: Option<Level>,
    /// The Custom level's settings.
    pub custom: Tuning,
    /// The game's difficulty select, as last seen: the ids it offers.
    pub menu: Option<Vec<u8>>,
    /// Set when a level was chosen (for the host's log).
    pub chosen: Option<Level>,
    /// The enemy numbers hook ([`crate::enemies`]): a mode can force a
    /// scale here; counts for logs.
    pub enemy_override: crate::enemies::Override,
    pub enemy_stats: crate::enemies::StatsHandle,
}

impl Default for Shared {
    fn default() -> Self {
        Shared {
            extra_levels: true,
            overlay: false,
            highlight: None,
            custom: Tuning::default(),
            menu: None,
            chosen: None,
            enemy_override: Default::default(),
            enemy_stats: Default::default(),
        }
    }
}

pub type Handle = Arc<Mutex<Shared>>;

/// The levels the list shows, given the game's own offer (`ids`).
pub fn offered(ids: &[u8], extra: bool) -> Vec<Level> {
    Level::MENU
        .into_iter()
        .filter(|l| match l.original() {
            // Easy and Extreme are always offered with the extra levels
            // (the game hides Easy and locks Extreme at first); they play
            // as the game's own.
            Some(EASY | EXTREME) if extra => true,
            Some(id) => ids.contains(&id),
            None => extra,
        })
        .collect()
}

/// Scales `v` by `pct` percent, keeping a non-zero value non-zero.
fn scale(v: i32, num: i32, den: i32) -> i32 {
    if v == 0 || den <= 0 {
        return v;
    }
    let r = (v as i64 * num as i64 / den as i64).clamp(-32767, 32767) as i32;
    if r == 0 {
        v.signum()
    } else {
        r
    }
}

/// The hooks (see the module notes).
pub struct DifficultyHooks {
    shared: Handle,
    /// Inside `Com_attack_use_food`.
    food: u32,
    /// `classTITLE_TASK` state before `move_main`: (this, mRno1, mRno2).
    title: Option<(u32, u8, u8)>,
    /// Inside `title_trans` drawing the difficulty list for the host's
    /// list: its heading and names are not drawn.
    trans_skipped: bool,
    /// The level chosen, written again after each `classSAVEDATA::reset`
    /// until the title menu is back (the new game clears the save image
    /// after the choice).
    pending: Option<Option<Active>>,
}

impl DifficultyHooks {
    pub fn new(shared: Handle) -> DifficultyHooks {
        DifficultyHooks { shared, food: 0, title: None, trans_skipped: false, pending: None }
    }

    fn shared(&self) -> std::sync::MutexGuard<'_, Shared> {
        self.shared.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Installs the difficulty hooks in `m`, with the enemy numbers hook
/// ([`crate::enemies`]) reading the PC block.
pub fn install(m: &mut crate::Machine, shared: Handle) {
    let (over, stats) = {
        let s = shared.lock().unwrap_or_else(|e| e.into_inner());
        (s.enemy_override.clone(), s.enemy_stats.clone())
    };
    let set = m.hooks.get_or_insert_with(|| Box::new(crate::hooks::Hooks::new()));
    set.add(Box::new(DifficultyHooks::new(shared)));
    set.add(Box::new(crate::enemies::EnemyHooks::new(Box::new(enemy_scale), over, stats)));
}

/// The enemy numbers of the level being played (`None`: as the game).
pub fn enemy_scale(g: &mut dyn sor_sim::guest::Guest) -> Option<crate::enemies::Scale> {
    let a = read_active(g)?;
    (a.tuning.enemies > 100).then(|| crate::enemies::Scale::percent(a.tuning.enemies))
}

// classWEAPON
const WEP_EQUIP_FLAG: u32 = 0x4e8;
const WEP_LIFE_MAX: u32 = 0x380;
const WEP_LIFE: u32 = 0x382;

// classTITLE_TASK
const T_RNO1: u32 = 1;
const T_RNO2: u32 = 2;
const T_RNO3: u32 = 3;
const T_CURSOR: u32 = 0x22;
const T_NUM: u32 = 0x24;
const T_IDS: u32 = 0x2f;

impl CallHook for DifficultyHooks {
    fn name(&self) -> &str {
        "difficulty"
    }

    fn net_save(&self, w: &mut sor_platform::Writer) -> bool {
        let t = |w: &mut sor_platform::Writer, t: &Tuning| {
            w.u8(t.base);
            w.u8(t.ai);
            for v in [t.taken, t.dealt, t.health, t.crowd, t.weapons, t.healing, t.enemies] {
                w.u16(v);
            }
        };
        w.u32(self.food);
        w.bool(self.title.is_some());
        let (a, b, c) = self.title.unwrap_or_default();
        w.u32(a);
        w.u8(b);
        w.u8(c);
        w.bool(self.trans_skipped);
        match self.pending {
            None => w.u8(0),
            Some(None) => w.u8(1),
            Some(Some(act)) => {
                w.u8(2);
                w.u8(Level::ALL.iter().position(|&l| l == act.level).unwrap_or(0) as u8);
                t(w, &act.tuning);
            }
        }
        // The host's settings that change the game.
        let s = self.shared();
        w.bool(s.extra_levels);
        t(w, &s.custom);
        let o = *s.enemy_override.lock().unwrap_or_else(|e| e.into_inner());
        w.bool(o.is_some());
        let o = o.unwrap_or(crate::enemies::Scale { percent: 0, max_alive: 0, spacing: 0.0 });
        w.u16(o.percent);
        w.u8(o.max_alive);
        w.u32(o.spacing.to_bits());
        true
    }

    fn net_load(&mut self, r: &mut sor_platform::Reader<'_>) -> Result<(), sor_platform::SnapError> {
        let t = |r: &mut sor_platform::Reader<'_>| -> Result<Tuning, sor_platform::SnapError> {
            Ok(Tuning { base: r.u8()?, ai: r.u8()?, taken: r.u16()?, dealt: r.u16()?, health: r.u16()?, crowd: r.u16()?, weapons: r.u16()?, healing: r.u16()?, enemies: r.u16()? })
        };
        let food = r.u32()?;
        let has_title = r.bool()?;
        let title = (r.u32()?, r.u8()?, r.u8()?);
        let trans_skipped = r.bool()?;
        let pending = match r.u8()? {
            0 => None,
            1 => Some(None),
            _ => {
                let level = Level::ALL.get(r.u8()? as usize).copied().unwrap_or(Level::Normal);
                Some(Some(Active { level, tuning: t(r)? }))
            }
        };
        let extra_levels = r.bool()?;
        let custom = t(r)?;
        let has_o = r.bool()?;
        let o = crate::enemies::Scale { percent: r.u16()?, max_alive: r.u8()?, spacing: f32::from_bits(r.u32()?) };
        self.food = food;
        self.title = has_title.then_some(title);
        self.trans_skipped = trans_skipped;
        self.pending = pending;
        let s = self.shared();
        let mut s = s;
        s.extra_levels = extra_levels;
        s.custom = custom;
        *s.enemy_override.lock().unwrap_or_else(|e| e.into_inner()) = has_o.then_some(o);
        Ok(())
    }

    fn rewind_save(&self) -> Option<Box<dyn std::any::Any + Send>> {
        Some(Box::new((self.food, self.title, self.trans_skipped, self.pending)))
    }

    fn rewind_load(&mut self, state: &(dyn std::any::Any + Send)) {
        type S = (u32, Option<(u32, u8, u8)>, bool, Option<Option<Active>>);
        if let Some((food, title, skipped, pending)) = state.downcast_ref::<S>() {
            self.food = *food;
            self.title = *title;
            self.trans_skipped = *skipped;
            self.pending = *pending;
        }
    }

    fn addrs(&self) -> Vec<u32> {
        vec![
            PL_LIFE_SET,
            COM_DAMAGE_LIFE_SET,
            EM_PARAMETER_READ,
            CHEER_CNT_ADD,
            WEAPON_INIT,
            USE_FOOD,
            SAVEDATA_RESET,
            TITLE_MAIN,
            TITLE_TRANS,
            SPR_DRAW,
        ]
    }

    fn before(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
        let arg = |i: usize| call.int.get(i).copied().unwrap_or(0);
        match call.addr {
            TITLE_MAIN => self.title_before(cx, arg(0) as u32),
            TITLE_TRANS => {
                // Type 3 is the difficulty list: the host draws its words.
                let (overlay, extra) = {
                    let s = self.shared();
                    (s.overlay, s.extra_levels)
                };
                self.trans_skipped = overlay && extra && arg(1) as u8 == 3;
            }
            SPR_DRAW => {
                if self.trans_skipped && (7..=11).contains(&(arg(1) as u32)) {
                    call.ret = Some((0, Ps2F32::ZERO));
                }
            }
            USE_FOOD => self.food += 1,
            PL_LIFE_SET => {
                let g = cx.guest();
                let Some(a) = read_active(g) else { return };
                let (life, flag) = (arg(1) as i32, arg(2) as i32);
                if flag < 0 {
                    return;
                }
                let t = a.tuning;
                let new = if life < 0 {
                    scale(life, t.taken as i32, 100)
                } else if life > 0 && self.food > 0 {
                    scale(life, t.healing as i32, 100)
                } else {
                    life
                };
                if new != life && call.int.len() > 1 {
                    call.int[1] = new as i64 as u64;
                }
            }
            COM_DAMAGE_LIFE_SET => {
                let g = cx.guest();
                let this = arg(0) as u32;
                let dmg = arg(1) as i32;
                // classCHARACTER::mChr_type (+1): 0 is the player, whose
                // damage goes through Pl_life_set.
                if dmg <= 0 || g.read_u8(this.wrapping_add(1)) == 0 {
                    return;
                }
                let Some(a) = read_active(g) else { return };
                let t = a.tuning;
                let new = scale(dmg, t.dealt as i32, t.health as i32);
                if new != dmg && call.int.len() > 1 {
                    call.int[1] = new as i64 as u64;
                }
            }
            CHEER_CNT_ADD => {
                let cnt = arg(2) as i32;
                if cnt <= 0 {
                    return;
                }
                let Some(a) = read_active(cx.guest()) else { return };
                let new = scale(cnt, a.tuning.crowd as i32, 100);
                if new != cnt && call.int.len() > 2 {
                    call.int[2] = new as i64 as u64;
                }
            }
            _ => {}
        }
    }

    fn after(&mut self, cx: &mut HookCx<'_>, call: &mut Call) {
        let arg = |i: usize| call.int.get(i).copied().unwrap_or(0);
        match call.addr {
            TITLE_MAIN => self.title_after(cx, arg(0) as u32),
            TITLE_TRANS => self.trans_skipped = false,
            USE_FOOD => self.food = self.food.saturating_sub(1),
            SAVEDATA_RESET => {
                if arg(0) as u32 == SAVEDATA {
                    if let Some(p) = self.pending {
                        write_active(cx.guest(), p);
                    }
                    cx.with_machine(|mut m| {
                        m.difficulty_unsettled = false;
                        (m, ())
                    });
                }
            }
            EM_PARAMETER_READ => {
                if arg(3) as i32 != PARAM_DIFFICULTY {
                    return;
                }
                let g = cx.guest();
                let Some(a) = read_active(g) else { return };
                if a.tuning.ai != a.tuning.base {
                    g.write_u64(arg(1) as u32, a.tuning.ai as u64);
                }
            }
            WEAPON_INIT => {
                let g = cx.guest();
                let w = arg(0) as u32;
                // The game scales by level only the weapons it marks
                // (`mWep_equip_flag & 3`); so does this.
                if g.read_u64(w.wrapping_add(WEP_EQUIP_FLAG)) & 3 == 0 {
                    return;
                }
                let Some(a) = read_active(g) else { return };
                if a.tuning.weapons == 100 {
                    return;
                }
                let max = g.read_i16(w.wrapping_add(WEP_LIFE_MAX)) as i32;
                let life = g.read_i16(w.wrapping_add(WEP_LIFE)) as i32;
                let new = scale(max, a.tuning.weapons as i32, 100).max(1);
                g.write_u16(w.wrapping_add(WEP_LIFE_MAX), new as i16 as u16);
                if life == max || life > new {
                    g.write_u16(w.wrapping_add(WEP_LIFE), new as i16 as u16);
                }
            }
            _ => {}
        }
    }
}

impl DifficultyHooks {
    /// Before the title's `move_main`: in the difficulty select, points the
    /// game's cursor at the base of the level highlighted in the host's list.
    fn title_before(&mut self, cx: &mut HookCx<'_>, this: u32) {
        let g = cx.guest();
        let (r1, r2, r3) = (g.read_u8(this + T_RNO1), g.read_u8(this + T_RNO2), g.read_u8(this + T_RNO3));
        self.title = Some((this, r1, r2));
        if r2 != 5 || r3 != 1 {
            return;
        }
        let n = (g.read_i8(this + T_NUM).clamp(0, 4)) as u32;
        let ids: Vec<u8> = (0..n).map(|i| g.read_u8(this + T_IDS + i)).collect();
        let (extra, hl) = {
            let mut s = self.shared();
            s.menu = Some(ids.clone());
            (s.extra_levels, s.highlight)
        };
        if !extra {
            return;
        }
        let Some(level) = hl else { return };
        let want = level.original().unwrap_or_else(|| level.tuning(&self.shared().custom).map_or(NORMAL, |t| t.base));
        // The game commits the id under its cursor; when the base is not
        // in its list (Easy or Extreme before the game offers them) another is
        // used and the byte is put right after the commit.
        let idx = ids.iter().position(|&i| i == want).unwrap_or(0);
        if g.read_i8(this + T_CURSOR) as i32 != idx as i32 {
            g.write_u8(this + T_CURSOR, idx as u8);
        }
    }

    /// After `move_main`: when the difficulty select was left by choosing
    /// (not backing out), sets the chosen level up.
    fn title_after(&mut self, cx: &mut HookCx<'_>, this: u32) {
        let Some((t, r1, r2)) = self.title.take() else { return };
        if t != this {
            return;
        }
        let g = cx.guest();
        let (n1, n2, n3) = (g.read_u8(this + T_RNO1), g.read_u8(this + T_RNO2), g.read_u8(this + T_RNO3));
        if !(n2 == 5 && n3 == 1) {
            self.shared().menu = None;
        }
        // The title menu again: a choice made before is spent.
        if n1 == 1 && n2 == 2 {
            self.pending = None;
            cx.with_machine(|mut m| {
                m.difficulty_unsettled = false;
                (m, ())
            });
        }
        // Left the select: backed out (to the title menu, mRno2 2) or chose.
        if r1 != 1 || r2 != 5 || n2 == 5 || (n1 == 1 && n2 == 2) {
            return;
        }
        let (extra, hl, custom) = {
            let mut s = self.shared();
            s.menu = None;
            (s.extra_levels, s.highlight, s.custom)
        };
        let g = cx.guest();
        let game = g.read_u8(GAME_LEVEL);
        let level = if extra { hl } else { None };
        let active = level.and_then(|l| l.tuning(&custom).map(|tuning| Active { level: l, tuning }));
        // An original level the game did not offer (Easy, Extreme) is set
        // here, in the same call that committed the choice.
        if let Some(l) = level {
            let want = l.original().unwrap_or_else(|| active.map_or(game, |a| a.tuning.base));
            if want != game {
                g.write_u8(GAME_LEVEL, want);
            }
        }
        write_active(g, active);
        self.pending = Some(active);
        cx.with_machine(|mut m| {
            m.difficulty_unsettled = true;
            (m, ())
        });
        let chosen = level.unwrap_or(match game {
            EASY => Level::Easy,
            HARD => Level::Hard,
            EXTREME => Level::Extreme,
            _ => Level::Normal,
        });
        self.shared().chosen = Some(chosen);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Ram(Vec<u8>);
    impl Bytes for Ram {
        fn rd8(&mut self, a: u32) -> u8 {
            self.0[a as usize]
        }
        fn wr8(&mut self, a: u32, v: u8) {
            self.0[a as usize] = v
        }
    }

    #[test]
    fn block_round_trips_and_checks_the_base() {
        let mut r = Ram(vec![0; 0x60_0000]);
        assert_eq!(read_active(&mut r), None);
        write_active(&mut r, None);
        assert!(r.0.iter().all(|&b| b == 0), "clearing an empty block writes nothing");
        let a = Active { level: Level::Nightmare, tuning: Tuning::NIGHTMARE };
        r.0[GAME_LEVEL as usize] = HARD;
        write_active(&mut r, Some(a));
        assert_eq!(read_active(&mut r), Some(a));
        assert_eq!(current(&mut r), Some(Level::Nightmare));
        // The game's byte changed under it: ignored.
        r.0[GAME_LEVEL as usize] = NORMAL;
        assert_eq!(read_active(&mut r), None);
        assert_eq!(current(&mut r), Some(Level::Normal));
        write_active(&mut r, None);
        assert!(r.0[BLOCK as usize..(BLOCK + BLOCK_LEN) as usize].iter().all(|&b| b == 0));
    }

    #[test]
    fn block_sits_in_the_save_reserve() {
        // classSAVEDATA::reserve is [u32; 154] at +0xcc8.
        assert!(BLOCK >= SAVEDATA + 0xcc8);
        assert_eq!(BLOCK + BLOCK_LEN, SAVEDATA + 0xcc8 + 154 * 4);
    }

    #[test]
    fn ini_round_trips() {
        let t = Tuning { base: HARD, ai: EXTREME, taken: 175, dealt: 60, health: 250, crowd: 30, weapons: 400, healing: 10, enemies: 250 };
        let text = t.to_ini(false);
        assert_eq!(Tuning::parse_ini(&text), (t, false));
        assert_eq!(Tuning::parse_ini(""), (Tuning::default(), true));
        let (c, _) = Tuning::parse_ini("damage_taken = 9000%\nbase = extreme\n");
        assert_eq!((c.taken, c.base), (Tuning::MAX, EXTREME));
    }

    #[test]
    fn scaling_keeps_sign_and_floor() {
        assert_eq!(scale(-10, 150, 100), -15);
        assert_eq!(scale(-1, 40, 100), -1);
        assert_eq!(scale(7, 100, 100), 7);
        assert_eq!(scale(10, 150, 75), 20);
        assert_eq!(scale(0, 500, 100), 0);
    }

    #[test]
    fn offered_levels() {
        let names = |v: Vec<Level>| v.into_iter().map(Level::name).collect::<Vec<_>>().join(",");
        assert_eq!(names(offered(&[NORMAL, HARD], true)), "Story,Easy,Normal,Hard,Extreme,Nightmare,Insane,Shadow of Rome,Custom");
        assert_eq!(names(offered(&[EASY, NORMAL, HARD, EXTREME], true)), "Story,Easy,Normal,Hard,Extreme,Nightmare,Insane,Shadow of Rome,Custom");
        assert_eq!(names(offered(&[NORMAL, HARD], false)), "Normal,Hard");
    }

    #[test]
    fn levels_have_codes() {
        for l in Level::ALL {
            assert_eq!(Level::from_code(l.code()), Some(l));
            assert_eq!(Level::parse(l.name()), Some(l));
        }
        assert_eq!(Level::from_code(0), None);
        // Codes of the levels saves already hold never move.
        assert_eq!(Level::Custom.code(), 8);
        assert_eq!(Level::ShadowOfRome.code(), 9);
        assert_eq!(Level::parse("shadow-of-rome"), Some(Level::ShadowOfRome));
    }

    #[test]
    fn enemy_numbers_in_the_block() {
        let mut r = Ram(vec![0; 0x60_0000]);
        r.0[GAME_LEVEL as usize] = HARD;
        let a = Active { level: Level::ShadowOfRome, tuning: Tuning::SHADOW_OF_ROME };
        write_active(&mut r, Some(a));
        assert_eq!(read_active(&mut r), Some(a));
        assert_eq!(read_active(&mut r).unwrap().tuning.enemies, 200);
        // A block from before enemy numbers (bytes 20..22 zero) plays as the game.
        r.0[BLOCK as usize + 20] = 0;
        r.0[BLOCK as usize + 21] = 0;
        assert_eq!(read_active(&mut r).unwrap().tuning.enemies, 100);
    }
}
