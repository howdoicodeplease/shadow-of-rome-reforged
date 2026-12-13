//! Findings recorded while porting batch 1, for the engineering plan.
//!
//! * [`TUNABLES`]: candidate gameplay constants for the tunables registry
//!   (values the original hard-codes that a modder may want to change).
//! * [`OUT_OF_SCOPE`]: functions `port-check` cannot verify by design.
//! * [`PAD_ASSUMPTIONS`]: places where game logic assumes a DualShock 2
//!   (button layout, analog ranges, pressure, vibration motors).
//!
//! Nothing here changes behaviour: the ports keep the original values.
//! Entries are (address, function, note). A raw literal dump for every
//! function is in the translator's `tunable-candidates.tsv`; this list is
//! the reviewed subset for this batch.

/// Candidate gameplay constants.
pub const TUNABLES: &[(u32, &str, &str)] = &[
    (
        0x15e7a0,
        "Pl_quickturn_ck",
        "quick turn needs stick speed > 2.0 and the stick pointing 1792 +- 256 \
         angle units (of 4096) away from the facing direction",
    ),
    (
        0x15e7a0,
        "Pl_quickturn_ck",
        "camera-related gate: |DAT_00523302| > 256 blocks the quick turn",
    ),
    (
        0x165da0,
        "Pl_turn_ck",
        "turn needs stick speed > 2.0 while the hold button (0x10000) is down",
    ),
    (
        0x15e920,
        "Pl_stepwalk_ck",
        "step-walk needs stick speed > 2.0 with hold (0x10000) and 0x400000 down",
    ),
    (
        0x1b80d0,
        "com_damage_stun_time_get",
        "default stun time 150 ticks (2.5 s); per-character stun and wake-up \
         times are scaled by the difficulty table DAT_004b1abc[DAT_004be304] / 100",
    ),
    (
        0x1fc640,
        "cheer_meter_mul",
        "crowd cheer meter is multiplied (int(float * mul)) and clamped to 0..mC9c",
    ),
    (
        0x1d3de0,
        "atck_disable_time_add",
        "enemy attack-disable timer (+0x1ba, ticks) is extended per call",
    ),
    (
        0x12d320,
        "classPAD::repeat_read",
        "menu key repeat: first delay PAD_REPEAT.Start, then every .Next ticks, \
         for the low 24 button bits",
    ),
];

/// DualShock 2 assumptions found in this batch.
pub const PAD_ASSUMPTIONS: &[(u32, &str, &str)] = &[
    (
        0x12cd40,
        "classPAD::analog_get_sub",
        "sticks are 8-bit, centre 128, range -128..127; the caller passes the \
         dead zone (`free`) and output scale (`dankai`). Asymmetric range: \
         positive side divides by 127 - free, negative by 128 - free",
    ),
    (
        0x12c830,
        "classPAD::input_data",
        "menu stepping reads virtual pad words On/Trg/Rep either raw \
         (PAD_DATA) or through the custom button map (PAD_CUSTOM)",
    ),
    (
        0x12d270,
        "classPAD::custom_read",
        "button remapping is a table of up to 32 (output, input) bit pairs per \
         pad (custom_add 0x12d1c0); a PC remapper can feed the same table",
    ),
    (
        0x12d320,
        "classPAD::repeat_read",
        "24 digital button bits are repeat-timed (DS2 has 16 digital buttons; \
         the upper bits are synthesised stick directions)",
    ),
    (
        0x12cf00,
        "classPAD::vib_list_set",
        "vibration is driven as DS2 motor lists: small motor on/off and large \
         motor 0-255 strength, with durations in ticks",
    ),
    (
        0x15ccd0,
        "Pl_attack_ck_cmd_drop",
        "weapon drop uses mPad_on bits 0x2000000 (right hand), 0x4000000 and \
         0x8000000 (head/shield) as separate buttons",
    ),
    (
        0x15ea60,
        "Pl_guard_ck",
        "guard is the digital button mapped to mPad_on bit 0x1000000",
    ),
    (
        0x15eaf0,
        "Pl_lockon_ck",
        "lock-on is hold (0x10000) plus 0x400000; analog speed from the left \
         stick gates movement checks at > 2.0",
    ),
];

/// Functions of this batch that `port-check` cannot verify by design, with
/// the reason. They stay unported in the tracker.
pub const OUT_OF_SCOPE: &[(u32, &str, &str)] = &[(
    0x147860,
    "Rpccall_Safe_thread",
    "the IOP RPC safe thread's idle loop (`b` to itself with nops): it never \
     returns, so every oracle case hits the step limit. It belongs to the \
     sor-platform layer (a host thread or nothing), not to sor-sim",
)];
