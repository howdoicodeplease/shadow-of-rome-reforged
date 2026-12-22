//! What can be placed in the arena being played: the Arena Maker's
//! catalogue.
//!
//! The game loads an area's placement files with the area
//! (`classPOS_INFO_MAN`, a list of works): fighters (kind 23), objects
//! (kind 25) and weapons or food (kind 26), for every difficulty and every
//! section of the area, each a table of *set infos* (what to make) and a
//! table of positions (where). The models those tables use are loaded with
//! the area, so whatever they name can be made there, and only that.

use sor_sim::guest::Guest;

/// `classPOS_INFO_MAN` (its list head).
const POS_INFO_MAN: u32 = 0x004b_1d70;
const KIND_FIGHTER: u8 = 23;
const KIND_OBJECT: u8 = 25;
const KIND_WEAPON: u8 = 26;
/// `ENEMY_SET_INFO` size; objects and weapons are 0x20.
pub const FIGHTER_INFO: u32 = 0x90;
const SMALL_INFO: u32 = 0x20;
const POS_ENTRY: u32 = 0x20;

/// One set info in guest memory, and where the game itself uses it.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    /// Address of the info.
    pub at: u32,
    pub bytes: Vec<u8>,
    /// Placement file and difficulty it came from.
    pub file: u8,
    pub level: u8,
    /// Places the game's own files put it (x, y, z, turn, sub type).
    pub spots: Vec<([f32; 3], i16, u8)>,
}

#[derive(Debug, Clone, Default)]
pub struct Tables {
    pub fighters: Vec<Entry>,
    pub objects: Vec<Entry>,
    pub weapons: Vec<Entry>,
}

/// Every set info the loaded area has.
pub fn tables(g: &mut dyn Guest) -> Tables {
    let mut out = Tables::default();
    let mut p = g.read_u32(POS_INFO_MAN);
    for _ in 0..512 {
        if p == 0 {
            break;
        }
        let (kind, file, level) = (g.read_u8(p), g.read_u8(p + 1), g.read_u8(p + 2));
        let (n_pos, pos, head) = (g.read_u32(p + 8).min(1024), g.read_u32(p + 12), g.read_u32(p + 16));
        p = g.read_u32(p + 4);
        let (list, size) = match kind {
            KIND_FIGHTER => (&mut out.fighters, FIGHTER_INFO),
            KIND_OBJECT => (&mut out.objects, SMALL_INFO),
            KIND_WEAPON => (&mut out.weapons, SMALL_INFO),
            _ => continue,
        };
        if head == 0 {
            continue;
        }
        for i in 0..g.read_u32(head).min(256) {
            let at = head + 0x10 + i * size;
            let bytes: Vec<u8> = (0..size).map(|o| g.read_u8(at + o)).collect();
            let spots = (0..if pos == 0 { 0 } else { n_pos })
                .map(|k| pos + k * POS_ENTRY)
                .filter(|&e| g.read_u8(e + 1) == bytes[0])
                .collect::<Vec<_>>()
                .into_iter()
                .map(|e| ([0, 4, 8].map(|o| f32::from_bits(g.read_u32(e + 0x10 + o))), g.read_u16(e + 0xa) as i16, g.read_u8(e + 4)))
                .collect();
            list.push(Entry { at, bytes, file, level, spots });
        }
    }
    out
}

/// [`tables`] from the host, between frames.
pub fn tables_of(m: &mut crate::Machine) -> Tables {
    tables(&mut crate::debug::RamGuest(&mut m.ram))
}

/// Every spot the loaded area's placement files use (read only).
pub fn spots_in(ram: &[u8]) -> Vec<[f32; 3]> {
    let r32 = |a: u32| ram.get(a as usize..a as usize + 4).map_or(0, |b| u32::from_le_bytes(b.try_into().expect("4 bytes")));
    let mut out = Vec::new();
    let mut p = r32(POS_INFO_MAN);
    for _ in 0..512 {
        if p == 0 {
            break;
        }
        let (kind, n, pos) = (r32(p) as u8, r32(p + 8).min(1024), r32(p + 12));
        p = r32(p + 4);
        if pos == 0 || ![KIND_FIGHTER, KIND_WEAPON].contains(&kind) {
            continue;
        }
        for e in (0..n).map(|k| pos + k * POS_ENTRY) {
            let at = [0, 4, 8].map(|o| f32::from_bits(r32(e + 0x10 + o)));
            if at.iter().all(|v| v.is_finite() && v.abs() < 60_000.0) && !out.contains(&at) {
                out.push(at);
            }
        }
    }
    out
}

/// A fighter's look, in words ("Gladiator, dark hair"). `None`: a body the
/// maker does not offer.
pub fn fighter_name(body: u8, look: u8) -> Option<&'static str> {
    Some(match (body, look & 3) {
        (0x00, 0) => "Giant, leopard skin",
        (0x00, 1) => "Giant, war paint",
        (0x00, 2) => "Giant, zebra skin",
        (0x00, _) => "Giant, bearded",
        (0x01, 0) => "Gladiator, purple kilt",
        (0x01, 1) => "Gladiator, bald, purple",
        (0x01, 2) => "Gladiator, tan kilt",
        (0x01, _) => "Gladiator, bald, tan",
        (0x02, 0) => "Prisoner",
        (0x02, 1) => "Prisoner, second look",
        (0x02, 2) => "Prisoner, third look",
        (0x02, _) => "Prisoner, fourth look",
        (0x03, 0) => "Amazon",
        (0x03, 1) => "Amazon, second look",
        (0x03, 2) => "Amazon, third look",
        (0x03, _) => "Amazon, fourth look",
        (0x0b, 0) => "Gladiator, green kilt",
        (0x0b, 1) => "Green kilt, second look",
        (0x0b, 2) => "Green kilt, third look",
        (0x0b, _) => "Green kilt, fourth look",
        (0x0f, _) => "Stone statue",
        _ => return None,
    })
}

/// The kind of fighter, for the list of what can be placed.
pub fn body_name(body: u8) -> Option<&'static str> {
    Some(match body {
        0x00 => "Giant",
        0x01 => "Gladiator",
        0x02 => "Prisoner",
        0x03 => "Amazon",
        0x0b => "Green gladiator",
        0x0f => "Stone statue",
        _ => return None,
    })
}

/// What a weapon id is, by the names the game itself shows. `None`: not
/// offered (arrows, body parts, ids nobody has seen).
pub fn weapon_name(id: u8) -> Option<&'static str> {
    Some(match id {
        0 => "Gladius",
        1 => "Scimitar",
        2 => "Mace",
        3 => "Halberd",
        4 => "Maul",
        6 => "Dagger",
        9 => "Rock",
        10 => "Spear",
        12 => "Bow",
        32 => "Rose",
        37 => "Meat",
        38 => "Cheese",
        39 => "Bread",
        48 => "Parma",
        49 => "Spike Shield",
        184 => "Roma Sai",
        214 => "Grand Halberd",
        215 => "Star Mace",
        _ => return None,
    })
}

pub fn is_food(id: u8) -> bool {
    matches!(id, 32 | 37..=39)
}

pub fn is_shield(id: u8) -> bool {
    matches!(id, 48 | 49)
}

/// The four places armour goes, as an arena file lists them.
pub const ARMOUR_SLOTS: [&str; 4] = ["Helmet", "Right shoulder", "Left shoulder", "Body armour"];

/// Armour for one of [`ARMOUR_SLOTS`]: id, name, and whether only giants
/// wear it.
pub const ARMOUR: [&[(u8, &str, bool)]; 4] = [
    &[(54, "Silver Helmet", false), (55, "Gold Helmet", false), (144, "Roma Helmet", false), (66, "Feathercrest Helmet", true), (67, "Bull Helm", true)],
    &[(50, "Shoulder guard", false), (64, "Giant's guard", true), (68, "Giant's spiked guard", true)],
    &[(51, "Shoulder guard", false), (65, "Giant's guard", true), (69, "Giant's spiked guard", true)],
    &[(52, "Armour", false), (53, "Heavy armour", false)],
];

/// A thing to put on the ground, by its set info's first bytes.
pub fn object_name(id: u8) -> Option<&'static str> {
    Some(match id {
        2 => "Catapult",
        58 => "Wooden panel",
        61 => "Lift",
        155 => "Stake fence",
        162 => "Iron fence",
        _ => return None,
    })
}
